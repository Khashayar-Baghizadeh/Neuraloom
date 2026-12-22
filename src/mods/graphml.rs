#![allow(dead_code)]

use std::fs::File;
use std::io::Error;
use std::io::prelude::*;
use std::path::Path;

use crate::mods::connector::NeuronalNetwork;

type GraphMlResult<T> = std::result::Result<T, GraphMlError>;

#[derive(Debug, thiserror::Error)]
pub enum GraphMlError {
    #[error("I/O operation error")]
    IOError(#[from] Error),
}

#[derive(Debug)]
pub struct GraphMl {
    content: String,
}

impl GraphMl {
    pub fn new() -> Self {
        GraphMl { content: String::new() }
    }

    fn write_attributes(&mut self) {
        self.content.push_str("<key id=\"d0\" for=\"node\" attr.name=\"subtype\" attr.type=\"int\"/>\n");
        self.content.push_str("<key id=\"d1\" for=\"node\" attr.name=\"x_coordinate\" attr.type=\"double\"/>\n");
        self.content.push_str("<key id=\"d2\" for=\"node\" attr.name=\"y_coordinate\" attr.type=\"double\"/>\n");
        self.content.push_str("<key id=\"d3\" for=\"node\" attr.name=\"z_coordinate\" attr.type=\"double\"/>\n");

        self.content.push_str("<key id=\"d4\" for=\"edge\" attr.name=\"state\" attr.type=\"int\"/>\n");
    }

    fn write_neurons(&mut self, network: &NeuronalNetwork) {
        for neuron in network.get_neurons() {
            self.content.push_str(format!("<node id=\"n{}\">\n", neuron.get_id().get_value()).as_str());
            self.content.push_str(format!("<data key=\"d0\">{}</data>\n", neuron.get_class().get_value()).as_str());
            self.content.push_str(format!("<data key=\"d1\">{}</data>\n", neuron.get_point().get_x()).as_str());
            self.content.push_str(format!("<data key=\"d2\">{}</data>\n", neuron.get_point().get_y()).as_str());
            self.content.push_str(format!("<data key=\"d3\">{}</data>\n", neuron.get_point().get_z()).as_str());
            self.content.push_str("</node>\n");
        }
    }

    fn write_connections(&mut self, network: &NeuronalNetwork) {
        let mut counter = 0;

        for (source_id, target_ids) in network.get_children() {
            for target_id in target_ids {
                self.content
                    .push_str(format!("<edge id=\"e{}\" source=\"n{}\" target=\"n{}\">\n", counter, source_id.get_value(), target_id.get_value(),).as_str());

                counter += 1;

                // self.content
                //     .push_str(format!("<data key=\"d4\">{}</data>\n", connection.get_state()).as_str());
                self.content.push_str("</edge>\n");
            }
        }
    }

    fn write_graph_element(&mut self, network: &NeuronalNetwork) {
        let directionality: &str = "directed";

        self.content.push_str(format!("<graph id=\"G\" edgedefault=\"{}\">\n", directionality).as_str());
        self.write_neurons(network);
        self.write_connections(network);
        self.content.push_str("</graph>\n");
    }

    pub fn write_as_graphml(&mut self, network: &NeuronalNetwork, path: &str) -> GraphMlResult<()> {
        self.content.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        self.content.push_str("<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\"\n");
        self.content.push_str("xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n");
        self.content.push_str("xsi:schemaLocation=\"http://graphml.graphdrawing.org/xmlns\n");
        self.content.push_str("http://graphml.graphdrawing.org/xmlns/1.0/graphml.xsd\">\n");

        self.write_attributes();
        self.write_graph_element(network);
        self.content.push_str("</graphml>");

        let path = Path::new(path);
        let mut file = File::create(path)?;
        file.write_all(self.content.as_bytes())?;

        Ok(())
    }
}
