//! Offline policy model only; never used to authorize actual packet rewriting.
//! The adapter must supply verified process incarnations, ordered endpoint
//! events and an independent destination authorization. A PID or port alone
//! is never proof of ownership.
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Process {
    pub pid: u32,
    pub creation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Protocol { Tcp, Udp }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Flow {
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub protocol: Protocol,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    pub owner: Process,
    pub endpoint: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Entry { Owned(Binding), Ambiguous }

#[derive(Debug)]
pub struct Gate {
    healthy: bool,
    max_flows: usize,
    allowed: HashSet<Process>,
    flows: HashMap<Flow, Entry>,
}

impl Gate {
    pub fn new(max_flows: usize, root: Process) -> Self {
        Self { healthy: true, max_flows, allowed: [root].into_iter().collect(), flows: HashMap::new() }
    }

    /// The caller must independently verify a dedicated child identity and
    /// retain a process handle. Never add a process by executable name alone.
    pub fn allow_verified_child(&mut self, process: Process) {
        if self.allowed.len() < 32 && self.healthy { self.allowed.insert(process); }
    }

    pub fn observe(&mut self, flow: Flow, binding: Binding) {
        if !self.healthy { return; }
        if let Some(entry) = self.flows.get_mut(&flow) {
            if *entry != Entry::Owned(binding) { *entry = Entry::Ambiguous; }
        } else if self.flows.len() >= self.max_flows {
            self.invalidate();
        } else {
            // Track foreign ownership too, so conflicting observations cannot
            // accidentally open a permission for a shared tuple.
            self.flows.insert(flow, Entry::Owned(binding));
        }
    }

    pub fn close(&mut self, flow: Flow, binding: Binding) {
        if self.flows.get(&flow) == Some(&Entry::Owned(binding)) {
            self.flows.remove(&flow);
        }
        // Ambiguity is sticky until a new, independently verified snapshot.
    }

    pub fn process_exited(&mut self, process: Process) {
        self.allowed.remove(&process);
        self.flows.retain(|_, entry| !matches!(entry, Entry::Owned(b) if b.owner == process));
    }

    pub fn invalidate(&mut self) {
        self.healthy = false;
        self.flows.clear();
        self.allowed.clear();
    }

    /// A positive result is a synthetic candidate only, not a packet verdict.
    /// UDP is deliberately excluded: shared/reused endpoints need further work.
    pub fn candidate(&self, flow: Flow, verified_destination: bool) -> bool {
        self.healthy && verified_destination && flow.protocol == Protocol::Tcp
            && matches!(self.flows.get(&flow), Some(Entry::Owned(b)) if self.allowed.contains(&b.owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn proc(pid: u32, creation: u64) -> Process { Process { pid, creation } }
    fn flow(port: u16) -> Flow {
        Flow { local: ([192, 0, 2, 1], port).into(), remote: ([198, 51, 100, 1], 443).into(), protocol: Protocol::Tcp }
    }
    fn binding(owner: Process, endpoint: u64) -> Binding { Binding { owner, endpoint } }

    #[test]
    fn same_remote_different_processes() {
        let root = proc(10, 100);
        let mut g = Gate::new(8, root);
        g.observe(flow(50001), binding(root, 1));
        g.observe(flow(50002), binding(proc(20, 200), 2));
        assert!(g.candidate(flow(50001), true));
        assert!(!g.candidate(flow(50002), true));
        assert!(!g.candidate(flow(50003), true));
        assert!(!g.candidate(flow(50001), false));
    }
    #[test]
    fn pid_reuse_is_not_identity() {
        let root = proc(10, 100);
        let mut g = Gate::new(8, root);
        g.observe(flow(1), binding(root, 1));
        g.process_exited(root);
        g.observe(flow(1), binding(proc(10, 101), 2));
        assert!(!g.candidate(flow(1), true));
    }
    #[test]
    fn conflicting_tuple_and_stale_close_do_not_authorize() {
        let root = proc(10, 100);
        let mut g = Gate::new(8, root);
        let a = binding(root, 1);
        let b = binding(proc(20, 200), 2);
        g.observe(flow(1), a);
        g.observe(flow(1), b);
        g.close(flow(1), a);
        g.close(flow(1), b);
        g.observe(flow(1), a);
        assert!(!g.candidate(flow(1), true));
    }
    #[test]
    fn child_requires_explicit_verified_identity() {
        let root = proc(10, 100);
        let child = proc(20, 200);
        let mut g = Gate::new(8, root);
        g.observe(flow(1), binding(child, 1));
        assert!(!g.candidate(flow(1), true));
        g.allow_verified_child(child);
        assert!(g.candidate(flow(1), true));
        g.process_exited(child);
        assert!(!g.candidate(flow(1), true));
    }
    #[test]
    fn event_loss_and_capacity_disable_all_candidates() {
        let root = proc(10, 100);
        let mut g = Gate::new(1, root);
        g.observe(flow(1), binding(root, 1));
        g.observe(flow(2), binding(root, 2));
        assert!(!g.candidate(flow(1), true));
        g.observe(flow(1), binding(root, 1));
        assert!(!g.candidate(flow(1), true));
        let mut g = Gate::new(8, root);
        g.observe(flow(1), binding(root, 1));
        g.invalidate();
        assert!(!g.candidate(flow(1), true));
    }
    #[test]
    fn tcp_close_and_udp_default() {
        let root = proc(10, 100);
        let mut g = Gate::new(8, root);
        let b = binding(root, 1);
        g.observe(flow(1), b);
        g.close(flow(1), b);
        assert!(!g.candidate(flow(1), true));
        let udp = Flow { protocol: Protocol::Udp, ..flow(1) };
        g.observe(udp, b);
        assert!(!g.candidate(udp, true));
    }
    #[test]
    fn ipv6_tuple_is_not_ipv4() {
        let root = proc(10, 100);
        let mut g = Gate::new(8, root);
        let v6 = Flow { local: "[2001:db8::1]:50001".parse().unwrap(), remote: "[2001:db8::2]:443".parse().unwrap(), protocol: Protocol::Tcp };
        g.observe(v6, binding(root, 1));
        assert!(g.candidate(v6, true));
        assert!(!g.candidate(flow(50001), true));
    }
}
