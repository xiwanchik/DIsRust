use quick_xml::de::DeError;
use std::error::Error;

use zbus_xml::{ArgDirection, Node};

#[test]
fn serde() -> Result<(), Box<dyn Error>> {
    let example = include_str!("data/sample_object0.xml");
    let node_r = Node::from_reader(example.as_bytes())?;
    let node = Node::try_from(example)?;
    assert_eq!(node, node_r);
    assert_eq!(node.interfaces().len(), 1);
    assert_eq!(node.interfaces()[0].methods().len(), 3);
    assert_eq!(
        node.interfaces()[0].methods()[0].args()[0]
            .direction()
            .unwrap(),
        ArgDirection::In
    );
    assert_eq!(node.nodes().len(), 4);

    let node_str: Node<'_> = example.try_into()?;
    assert_eq!(node_str.interfaces().len(), 1);
    assert_eq!(node_str.nodes().len(), 4);

    let mut writer = Vec::with_capacity(128);
    node.to_writer(&mut writer).unwrap();
    Ok(())
}

#[test]
fn invalid_arg_type() {
    let input = include_str!("data/invalid_arg_type.xml");
    assert!(matches!(
        Node::try_from(input),
        Err(zbus_xml::Error::QuickXml(DeError::Custom(_)))
    ));
}

#[test]
fn xml_roundtrip_keeps_introspection_data() {
    let input = include_str!("data/sample_object0.xml");
    let node = Node::try_from(input).unwrap();
    let mut output = Vec::new();
    node.to_writer(&mut output).unwrap();
    let decoded = Node::from_reader(output.as_slice()).unwrap();
    assert_eq!(decoded, node);
}

#[test]
fn io_failure_is_reported() {
    struct BrokenWriter;
    impl std::io::Write for BrokenWriter {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("test writer failure"))
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    let node = Node::try_from(include_str!("data/sample_object0.xml")).unwrap();
    assert!(matches!(node.to_writer(BrokenWriter), Err(zbus_xml::Error::QuickXmlSerialize(_))));
}

#[test]
fn absent_optional_attributes_are_not_serialized_as_empty_strings() {
    let input = r#"<node><interface name="org.example.Test"><method name="Call"><arg type="s"/></method></interface></node>"#;
    let node = Node::try_from(input).unwrap();
    let mut output = Vec::new();
    node.to_writer(&mut output).unwrap();
    let xml = std::str::from_utf8(&output).unwrap();
    assert!(!xml.contains("direction=\"\""));
    assert!(!xml.contains("name=\"\""));
    assert_eq!(Node::try_from(xml).unwrap(), node);
}
