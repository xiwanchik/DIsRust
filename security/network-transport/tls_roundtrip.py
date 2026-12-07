"""Local TLS 1.2/1.3 interoperability; real certificate and hostname validation."""
import pathlib
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time

def run(exe, cert, key, version, mode):
    server_ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    server_ctx.minimum_version = server_ctx.maximum_version = version
    server_ctx.load_cert_chain(cert, key)
    client_ctx = ssl.create_default_context(cafile=str(cert))
    client_ctx.minimum_version = client_ctx.maximum_version = version
    assert client_ctx.check_hostname and client_ctx.verify_mode == ssl.CERT_REQUIRED
    payload = b"disrust-local-test:" + bytes(range(256)) * 32
    errors = []
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(12)
        target = "%s:%s" % listener.getsockname()
        def server():
            try:
                raw, _ = listener.accept()
                with raw:
                    raw.settimeout(10)
                    with server_ctx.wrap_socket(raw, server_side=True) as tls:
                        data = bytearray()
                        while len(data) < len(payload):
                            chunk = tls.recv(len(payload)-len(data))
                            if not chunk:
                                raise AssertionError("short payload")
                            data.extend(chunk)
                        assert bytes(data) == payload
                        tls.sendall(payload[::-1])
                        tls.unwrap().close()
            except Exception as e:
                errors.append(repr(e))
        worker = threading.Thread(target=server, daemon=True)
        worker.start()
        started = time.monotonic()
        p = subprocess.Popen([exe, mode, target], stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, text=True)
        try:
            line = p.stdout.readline().strip()
            assert line.startswith("READY 127.0.0.1:"), line
            host, port = line.split()[1].rsplit(":", 1)
            with socket.create_connection((host, int(port)), timeout=10) as raw:
                with client_ctx.wrap_socket(raw, server_hostname="localhost") as tls:
                    assert tls.version() in ("TLSv1.2", "TLSv1.3")
                    tls.sendall(payload)
                    data = bytearray()
                    while len(data) < len(payload):
                        chunk = tls.recv(len(payload)-len(data))
                        assert chunk
                        data.extend(chunk)
                    assert bytes(data) == payload[::-1]
                    tls.unwrap().close()
            stdout, stderr = p.communicate(timeout=15)
            worker.join(timeout=12)
            assert not worker.is_alive() and not errors, errors
            assert p.returncode == 0, (stdout, stderr)
            assert ("DONE reframed=" + str(mode == "reframe").lower()) in stdout, stdout
            print(f"PASS {version.name} {mode}: validated certificate, bidirectional {len(payload)} bytes, elapsed_ms={(time.monotonic()-started)*1000:.1f}")
        finally:
            if p.poll() is None:
                p.kill()
                p.communicate()

def reject_wrong_hostname(exe, cert, key, mode):
    server_ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    server_ctx.load_cert_chain(cert, key)
    client_ctx = ssl.create_default_context(cafile=str(cert))
    errors = []
    rejected = []
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(10)
        target = "%s:%s" % listener.getsockname()
        def server():
            try:
                raw, _ = listener.accept()
                with raw:
                    raw.settimeout(5)
                    try:
                        with server_ctx.wrap_socket(raw, server_side=True):
                            errors.append("invalid hostname unexpectedly completed handshake")
                    except ssl.SSLError:
                        rejected.append(True)
            except Exception as e:
                errors.append(repr(e))
        worker = threading.Thread(target=server, daemon=True)
        worker.start()
        p = subprocess.Popen([exe, mode, target], stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, text=True)
        try:
            line = p.stdout.readline().strip()
            assert line.startswith("READY 127.0.0.1:"), line
            host, port = line.split()[1].rsplit(":", 1)
            with socket.create_connection((host, int(port)), timeout=5) as raw:
                try:
                    with client_ctx.wrap_socket(raw, server_hostname="wrong.invalid"):
                        raise AssertionError("certificate hostname mismatch was accepted")
                except ssl.SSLCertVerificationError:
                    pass
            p.communicate(timeout=10)
            worker.join(timeout=10)
            assert not worker.is_alive() and not errors and rejected, errors
            print(f"PASS {mode}: wrong certificate hostname rejected")
        finally:
            if p.poll() is None:
                p.kill()
                p.communicate()

def main():
    exe = str(pathlib.Path(sys.argv[1]).resolve())
    with tempfile.TemporaryDirectory() as tmp:
        cert, key = pathlib.Path(tmp)/"cert.pem", pathlib.Path(tmp)/"key.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                        "-days", "1", "-subj", "/CN=localhost", "-addext",
                        "subjectAltName=DNS:localhost", "-keyout", str(key),
                        "-out", str(cert)], check=True, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL)
        for version in (ssl.TLSVersion.TLSv1_2, ssl.TLSVersion.TLSv1_3):
            for mode in ("direct", "reframe"):
                run(exe, cert, key, version, mode)
        for mode in ("direct", "reframe"):
            reject_wrong_hostname(exe, cert, key, mode)
if __name__ == "__main__":
    main()
