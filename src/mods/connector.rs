#![allow(unused)]

use rand::Rng;
use rand::rngs::ThreadRng;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::mods::data_loader::{
    ArborAngles, ArborDistances, Class, ConnectionProbability, Count, Id, Layer, Morphology, Neuron, Plane, Point, bake_intersection_points_to_neurons,
    calculate_dot_product, calculate_magnitude, group_neurons_by_class,
};
use crate::mods::graphml::GraphMl;

pub struct NeuronalNetwork {
    connections_count: u64,
    children: RefCell<HashMap<Id, HashSet<Id>>>,
    neurons: RefCell<HashSet<Neuron>>,
}

impl NeuronalNetwork {
    fn new() -> Self {
        NeuronalNetwork { connections_count: 0, children: RefCell::new(HashMap::new()), neurons: RefCell::new(HashSet::new()) }
    }

    fn get_neurons_number(&self) -> u64 {
        self.neurons.borrow().len() as u64
    }

    fn get_connections_number(&self) -> u64 {
        self.connections_count
    }

    fn add_connection(&mut self, source_neuron: Neuron, target_neuron: Neuron) {
        self.neurons.borrow_mut().insert(source_neuron);
        self.neurons.borrow_mut().insert(target_neuron);
        self.connections_count += 1;
        self.children.borrow_mut().entry(source_neuron.get_id()).or_default().insert(target_neuron.get_id());
    }

    fn get_children_of(&self, id: Id) -> HashSet<Id> {
        self.children.borrow()[&id].clone()
    }

    pub fn get_children(&self) -> HashMap<Id, HashSet<Id>> {
        self.children.borrow().clone()
    }

    pub fn get_neurons(&self) -> HashSet<Neuron> {
        self.neurons.borrow().clone()
    }
}

fn count_total_eligible_neurons(
    grouped_neurons_by_class: &HashMap<Class, Vec<Neuron>>,
    classes_connectivities: &HashMap<Class, HashSet<Class>>,
    classes_connection_probabilities: &HashMap<Class, HashMap<Class, ConnectionProbability>>,
    classes_morphologies: &HashMap<Class, Morphology>,
    classes_arbor_distances: &HashMap<Class, ArborDistances>,
    classes_arbor_angles: &HashMap<Class, ArborAngles>,
    classes_layers: &HashMap<Class, Layer>,
    trajectory_guides: &HashMap<String, Vec<Plane>>,
    baked_intersection_points_to_neurons: &HashMap<Id, (Vec<Point>, Vec<Plane>)>,
    rng: &mut ThreadRng,
) -> HashMap<Class, HashMap<Class, u32>> {
    let mut total_eligible_neurons_count: HashMap<Class, HashMap<Class, u32>> = HashMap::new();

    for (source_class, source_neurons) in grouped_neurons_by_class {
        for (target_class, target_neurons) in grouped_neurons_by_class {
            let are_connected = classes_connectivities.get(source_class).unwrap().contains(target_class);

            if !are_connected {
                continue;
            }

            let mut class_eligible_neurons_count = Arc::new(Mutex::new(0));

            for source_neuron in source_neurons {
                target_neurons.par_iter().for_each(|target_neuron| {
                    if source_neuron.get_id() != target_neuron.get_id() {
                        let source_morphology = classes_morphologies.get(source_class).unwrap();
                        let target_morphology = classes_morphologies.get(target_class).unwrap();
                        let layers_count = source_morphology.get_soma_locations().len();
                        
                        let mut is_eligible = false;

                        for layer_index in 0..layers_count {
                            let distance = source_neuron.get_distance_from(target_neuron);
                            let source_axonal_distance = classes_arbor_distances.get(source_class).unwrap().get_axonal_distances()[layer_index];
                            let target_dendritic_distance = classes_arbor_distances.get(target_class).unwrap().get_dendritic_distances()[layer_index];
                            let maximum_possible_distance = source_axonal_distance + target_dendritic_distance;
                            let maximum_possible_distance = (maximum_possible_distance / 1000.0).powf(2.0);

                            if distance < maximum_possible_distance {
                                let is_source_axon_in_layer = source_morphology.get_axon_locations()[layer_index];
                                let is_target_dendrite_in_layer = target_morphology.get_dendrite_locations()[layer_index];
                                let is_source_soma_in_layer = source_morphology.get_soma_locations()[layer_index];
                                let is_target_soma_in_layer = target_morphology.get_soma_locations()[layer_index];

                                if is_source_axon_in_layer && is_target_dendrite_in_layer {
                                    if is_source_soma_in_layer && is_target_soma_in_layer {
                                        is_eligible = true;
                                    } else if is_source_soma_in_layer && !is_target_soma_in_layer {
                                        let target_layer = classes_layers.get(target_class).unwrap();
                                        let connection_layer = Layer::new(layer_index as u32);
                                        let angle = target_neuron.get_angle_from(
                                            source_neuron,
                                            *target_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let maximum_possible_angle = classes_arbor_angles.get(target_class).unwrap().get_dendritic_angles()[layer_index];
                                        if angle > 0.0 && angle < maximum_possible_angle {
                                            is_eligible = true;
                                        }
                                    } else if !is_source_soma_in_layer && is_target_soma_in_layer {
                                        let source_layer = classes_layers.get(source_class).unwrap();
                                        let connection_layer = Layer::new(layer_index as u32);
                                        let angle = source_neuron.get_angle_from(
                                            target_neuron,
                                            *source_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let maximum_possible_angle = classes_arbor_angles.get(source_class).unwrap().get_axonal_angles()[layer_index];
                                        if angle > 0.0 && angle < maximum_possible_angle {
                                            is_eligible = true;
                                        }
                                    } else if !is_source_soma_in_layer && !is_target_soma_in_layer {
                                        let connection_layer = Layer::new(layer_index as u32);

                                        let source_layer = classes_layers.get(source_class).unwrap();
                                        let source_intersection_point = source_neuron.get_intersection_point(
                                            *source_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let source_to_intersection_vector = vec![
                                            source_intersection_point.get_x() - source_neuron.get_point().get_x(),
                                            source_intersection_point.get_y() - source_neuron.get_point().get_y(),
                                            source_intersection_point.get_z() - source_neuron.get_point().get_z(),
                                        ];

                                        let target_layer = classes_layers.get(target_class).unwrap();
                                        let target_intersection_point = target_neuron.get_intersection_point(
                                            *source_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let target_to_intersection_vector = vec![
                                            target_intersection_point.get_x() - target_neuron.get_point().get_x(),
                                            target_intersection_point.get_y() - target_neuron.get_point().get_y(),
                                            target_intersection_point.get_z() - target_neuron.get_point().get_z(),
                                        ];

                                        let dot_product = calculate_dot_product(&source_to_intersection_vector, &target_to_intersection_vector);
                                        let source_to_intersection_vector_size = calculate_magnitude(&source_to_intersection_vector);
                                        let target_to_intersection_vector_size = calculate_magnitude(&target_to_intersection_vector);
                                        let angle_cos = dot_product / (source_to_intersection_vector_size * target_to_intersection_vector_size);
                                        let angle_cos = angle_cos.clamp(-1.0, 1.0);
                                        let angle_in_radians = angle_cos.acos();
                                        let angle = angle_in_radians.to_degrees();

                                        let maximum_possible_angle = classes_arbor_angles.get(source_class).unwrap().get_axonal_angles()[layer_index];
                                        if angle > 0.0 && angle < maximum_possible_angle {
                                            is_eligible = true;
                                        }
                                    }
                                } else if is_source_axon_in_layer && is_target_soma_in_layer {
                                    is_eligible = true;
                                }
                            }
                        }
                        
                        if is_eligible {
                            *class_eligible_neurons_count.lock().unwrap() += 1;
                        }
                    }
                });
            }

            total_eligible_neurons_count.entry(*source_class).or_default().insert(*target_class, *class_eligible_neurons_count.lock().unwrap());
        }
    }

    total_eligible_neurons_count
}

pub fn uni_connect(
    grouped_neurons_by_class: &HashMap<Class, Vec<Neuron>>,
    classes_connectivities: &HashMap<Class, HashSet<Class>>,
    classes_connection_probabilities: &HashMap<Class, HashMap<Class, ConnectionProbability>>,
    classes_morphologies: &HashMap<Class, Morphology>,
    classes_arbor_distances: &HashMap<Class, ArborDistances>,
    classes_arbor_angles: &HashMap<Class, ArborAngles>,
    classes_layers: &HashMap<Class, Layer>,
    trajectory_guides: &HashMap<String, Vec<Plane>>,
    baked_intersection_points_to_neurons: &HashMap<Id, (Vec<Point>, Vec<Plane>)>,
    total_eligible_neurons_count: &HashMap<Class, HashMap<Class, u32>>,
    rng: &mut ThreadRng,
) -> NeuronalNetwork {
    let mut neuronal_network = NeuronalNetwork::new();

    for (source_class, source_neurons) in grouped_neurons_by_class {
        for (target_class, target_neurons) in grouped_neurons_by_class {
            let are_connected = classes_connectivities.get(source_class).unwrap().contains(target_class);

            if !are_connected {
                continue;
            }

            for source_neuron in source_neurons {
                let eligible_target_neurons: Arc<Mutex<HashSet<Neuron>>> = Arc::new(Mutex::new(HashSet::new()));
                target_neurons.par_iter().for_each(|target_neuron| {
                    if source_neuron.get_id() != target_neuron.get_id() {
                        let source_morphology = classes_morphologies.get(source_class).unwrap();
                        let target_morphology = classes_morphologies.get(target_class).unwrap();
                        let layers_count = source_morphology.get_soma_locations().len();

                        for layer_index in 0..layers_count {
                            let distance = source_neuron.get_distance_from(target_neuron);
                            let source_axonal_distance = classes_arbor_distances.get(source_class).unwrap().get_axonal_distances()[layer_index];
                            let target_dendritic_distance = classes_arbor_distances.get(target_class).unwrap().get_dendritic_distances()[layer_index];
                            let maximum_possible_distance = source_axonal_distance + target_dendritic_distance;
                            let maximum_possible_distance = (maximum_possible_distance / 1000.0).powf(2.0);

                            if distance < maximum_possible_distance {
                                let is_source_axon_in_layer = source_morphology.get_axon_locations()[layer_index];
                                let is_target_dendrite_in_layer = target_morphology.get_dendrite_locations()[layer_index];
                                let is_source_soma_in_layer = source_morphology.get_soma_locations()[layer_index];
                                let is_target_soma_in_layer = target_morphology.get_soma_locations()[layer_index];

                                if is_source_axon_in_layer && is_target_dendrite_in_layer {
                                    if is_source_soma_in_layer && is_target_soma_in_layer {
                                        eligible_target_neurons.lock().unwrap().insert(*target_neuron);
                                    } else if is_source_soma_in_layer && !is_target_soma_in_layer {
                                        let target_layer = classes_layers.get(target_class).unwrap();
                                        let connection_layer = Layer::new(layer_index as u32);
                                        let angle = target_neuron.get_angle_from(
                                            source_neuron,
                                            *target_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let maximum_possible_angle = classes_arbor_angles.get(target_class).unwrap().get_dendritic_angles()[layer_index];
                                        if angle > 0.0 && angle < maximum_possible_angle {
                                            eligible_target_neurons.lock().unwrap().insert(*target_neuron);
                                        }
                                    } else if !is_source_soma_in_layer && is_target_soma_in_layer {
                                        let source_layer = classes_layers.get(source_class).unwrap();
                                        let connection_layer = Layer::new(layer_index as u32);
                                        let angle = source_neuron.get_angle_from(
                                            target_neuron,
                                            *source_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let maximum_possible_angle = classes_arbor_angles.get(source_class).unwrap().get_axonal_angles()[layer_index];
                                        if angle > 0.0 && angle < maximum_possible_angle {
                                            eligible_target_neurons.lock().unwrap().insert(*target_neuron);
                                        }
                                    } else if !is_source_soma_in_layer && !is_target_soma_in_layer {
                                        let connection_layer = Layer::new(layer_index as u32);

                                        let source_layer = classes_layers.get(source_class).unwrap();
                                        let source_intersection_point = source_neuron.get_intersection_point(
                                            *source_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let source_to_intersection_vector = vec![
                                            source_intersection_point.get_x() - source_neuron.get_point().get_x(),
                                            source_intersection_point.get_y() - source_neuron.get_point().get_y(),
                                            source_intersection_point.get_z() - source_neuron.get_point().get_z(),
                                        ];

                                        let target_layer = classes_layers.get(target_class).unwrap();
                                        let target_intersection_point = target_neuron.get_intersection_point(
                                            *source_layer,
                                            connection_layer,
                                            trajectory_guides,
                                            baked_intersection_points_to_neurons,
                                        );
                                        let target_to_intersection_vector = vec![
                                            target_intersection_point.get_x() - target_neuron.get_point().get_x(),
                                            target_intersection_point.get_y() - target_neuron.get_point().get_y(),
                                            target_intersection_point.get_z() - target_neuron.get_point().get_z(),
                                        ];

                                        let dot_product = calculate_dot_product(&source_to_intersection_vector, &target_to_intersection_vector);
                                        let source_to_intersection_vector_size = calculate_magnitude(&source_to_intersection_vector);
                                        let target_to_intersection_vector_size = calculate_magnitude(&target_to_intersection_vector);
                                        let angle_cos = dot_product / (source_to_intersection_vector_size * target_to_intersection_vector_size);
                                        let angle_cos = angle_cos.clamp(-1.0, 1.0);
                                        let angle_in_radians = angle_cos.acos();
                                        let angle = angle_in_radians.to_degrees();

                                        let maximum_possible_angle = classes_arbor_angles.get(source_class).unwrap().get_axonal_angles()[layer_index];
                                        if angle > 0.0 && angle < maximum_possible_angle {
                                            eligible_target_neurons.lock().unwrap().insert(*target_neuron);
                                        }
                                    }
                                } else if is_source_axon_in_layer && is_target_soma_in_layer {
                                    eligible_target_neurons.lock().unwrap().insert(*target_neuron);
                                }
                            }
                        }
                    }
                });

                let required_neurons_number =
                    (classes_connection_probabilities.get(source_class).unwrap().get(target_class).unwrap().get_value()) * target_neurons.len() as f64;
                let required_neurons_fraction = ((source_neurons.len() as f64 * required_neurons_number)
                    / *total_eligible_neurons_count.get(source_class).unwrap().get(target_class).unwrap() as f64);

                for neuron in eligible_target_neurons.lock().unwrap().iter() {
                    let random_number = rng.random_range(0.0..1.0);

                    if random_number < required_neurons_fraction {
                        neuronal_network.add_connection(*source_neuron, *neuron);
                    }
                }
            }
        }
    }

    neuronal_network
}

pub fn multi_connect(
    iteration_number: u32,
    classes_connectivities: &HashMap<Class, HashSet<Class>>,
    classes_connection_probabilities: &HashMap<Class, HashMap<Class, ConnectionProbability>>,
    classes_morphologies: &HashMap<Class, Morphology>,
    classes_arbor_distances: &HashMap<Class, ArborDistances>,
    classes_arbor_angles: &HashMap<Class, ArborAngles>,
    classes_layers: &HashMap<Class, Layer>,
    trajectory_guides: &HashMap<String, Vec<Plane>>,
    rng: &mut ThreadRng,
    classes_counts: &HashMap<Class, Count>,
    filtered_and_grouped_points: &HashMap<Layer, Vec<Point>>,
    layers_classes: &HashMap<Layer, Vec<Class>>,
    output_dir: String,
    variation_ratio_threshold: f64,
) {
    for i in (0..iteration_number) {
        println!("Generating dentate gyrus connectivity model number {}...", i + 1);
        let timer = std::time::Instant::now();

        let grouped_neurons_by_class = group_neurons_by_class(&filtered_and_grouped_points, &classes_counts, &layers_classes, rng, variation_ratio_threshold).unwrap();
        println!("Grouped neurons by class in {} seconds", timer.elapsed().as_secs());
        let timer = std::time::Instant::now();

        let baked_intersection_points_to_neurons = bake_intersection_points_to_neurons(&grouped_neurons_by_class, &trajectory_guides).unwrap();
        println!("Baked intersection points to neurons in {} seconds", timer.elapsed().as_secs());
        let timer = std::time::Instant::now();

        let total_eligible_neurons = count_total_eligible_neurons(
            &grouped_neurons_by_class,
            &classes_connectivities,
            &classes_connection_probabilities,
            &classes_morphologies,
            &classes_arbor_distances,
            &classes_arbor_angles,
            &classes_layers,
            &trajectory_guides,
            &baked_intersection_points_to_neurons,
            rng,
        );
        println!("Adjusting connection probability estimates in {} seconds", timer.elapsed().as_secs());
        let timer = std::time::Instant::now();

        let neuronal_network = uni_connect(
            &grouped_neurons_by_class,
            &classes_connectivities,
            &classes_connection_probabilities,
            &classes_morphologies,
            &classes_arbor_distances,
            &classes_arbor_angles,
            &classes_layers,
            &trajectory_guides,
            &baked_intersection_points_to_neurons,
            &total_eligible_neurons,
            rng,
        );
        println!("Generated dentate gyrus connectivity model number {} in {} seconds", i + 1, timer.elapsed().as_secs());
        println!("The model contains {} neurons and {} connections", neuronal_network.get_neurons_number(), neuronal_network.get_connections_number());
        let timer = std::time::Instant::now();

        let mut graph = GraphMl::new();
        let graph_dir = format!("{}/dg_{}.graphml", output_dir.as_str(), i + 1);
        graph.write_as_graphml(&neuronal_network, &graph_dir);
        println!("Saved dentate gyrus connectivity model as GraphML file in {} seconds", timer.elapsed().as_secs());
        println!("=======");
    }
}
