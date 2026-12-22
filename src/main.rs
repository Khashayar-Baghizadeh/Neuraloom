#![allow(unused)]

pub mod mods;

use clap::Parser;
use rand::Rng;
use rand::rng;
use std::path::PathBuf;

use crate::mods::connector::{NeuronalNetwork, multi_connect, uni_connect};
use crate::mods::data_loader::{
    Class, bake_intersection_points_to_neurons, filter_and_group_points, load_classes_arbor_angles, load_classes_arbor_distances,
    load_classes_connection_probabilities, load_classes_connectivities, load_classes_counts, load_classes_layers, load_classes_morphologies,
    load_trajectory_guides, reverse_classes_layers, load_cut_volumes,
};
use crate::mods::graphml::GraphMl;

#[derive(Debug, Parser)]
#[command(version("1.0.0"), about("A command-line tool to generate neuroanatomically accurate dentate gyrus connectivity models from the inputs in data/"))]
struct Args {
    /// Specify number of dentate gyrus connectivity models to generate
    #[arg(short('n'))]
    num_models: u32,

    /// Specify output directory
    #[arg(short('o'))]
    output_dir: Option<String>,

    /// Specify variation ratio threshold
    #[arg(short('v'))]
    variation_ratio_threshold: Option<f64>,
}

fn main() {
    let args = Args::parse();
    let input_dir = "data/".to_string();
    let num_models = args.num_models;
    let output_dir = match args.output_dir {
        Some(dir) => dir,
        None => ".".to_string(),
    };
    let variation_ratio_threshold = match args.variation_ratio_threshold {
        Some(value) => value,
        None => 0.0,
    };

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_connectivities.csv");
    let classes_connectivities = load_classes_connectivities(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_connection_probabilities.csv");
    let classes_connection_probabilities = load_classes_connection_probabilities(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_morphologies.csv");
    let classes_morphologies = load_classes_morphologies(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_arbor_distances.csv");
    let classes_arbor_distances = load_classes_arbor_distances(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_arbor_angles.csv");
    let classes_arbor_angles = load_classes_arbor_angles(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("guides/");
    let trajectory_guides = load_trajectory_guides(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();                 
    data_dir.push_str("cut_volumes.csv");                          
    let cut_volumes = load_cut_volumes(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_layers.csv");
    let classes_layers = load_classes_layers(&data_dir).unwrap();

    let mut data_dir = input_dir.clone();
    data_dir.push_str("classes_counts.csv");
    let classes_counts = load_classes_counts(&data_dir, cut_volumes, classes_layers.clone()).unwrap();

    let layers_classes = reverse_classes_layers(classes_layers.clone()).unwrap();

    let mut plane_data_dir = input_dir.clone();
    plane_data_dir.push_str("planes/");
    let mut point_data_dir = input_dir.clone();
    point_data_dir.push_str("points/");
    let filtered_and_grouped_points = filter_and_group_points(&plane_data_dir, &point_data_dir).unwrap();

    let mut rng = rng();

    multi_connect(
        num_models,
        &classes_connectivities,
        &classes_connection_probabilities,
        &classes_morphologies,
        &classes_arbor_distances,
        &classes_arbor_angles,
        &classes_layers,
        &trajectory_guides,
        &mut rng,
        &classes_counts,
        &filtered_and_grouped_points,
        &layers_classes,
        output_dir,
        variation_ratio_threshold,
    );
}
