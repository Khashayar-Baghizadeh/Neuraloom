#![allow(unused)]

use atomic_refcell::AtomicRefCell;
use csv::ReaderBuilder;
use rand::Rng;
use rand::prelude::SliceRandom;
use rand::rng;
use rand::rngs::ThreadRng;
use rayon::prelude::*;
use serde::Deserialize;
use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::fs::read_dir;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::result::Result;
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DataLoaderError {
    #[error("Failed to read directory `{dir_path}`: {source}")]
    ReadDir {
        dir_path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to read directory entry `{dir_path}`: {source}")]
    ReadDirEntry {
        dir_path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Missing file stem in path: `{0}`")]
    MissingFileStem(PathBuf),

    #[error("Invalid Unicode in path: `{0}`")]
    InvalidUnicode(PathBuf),

    #[error("Empty file name in path: `{0}`")]
    EmptyFileName(PathBuf),

    #[error("Failed to read CSV file `{file_path}`: {source}")]
    ReadCsvFile {
        file_path: PathBuf,
        #[source]
        source: csv::Error,
    },

    #[error("Failed to read CSV file entry `{file_path}`: {source}")]
    ReadCsvFileEntry {
        file_path: PathBuf,
        #[source]
        source: csv::Error,
    },

    #[error("Invalid character in file name: `{0}`")]
    InvalidChar(char),

    #[error("Missing layer: `{0}`")]
    MissingLayer(u32),

    #[error("Layer not found: `{0}`")]
    LayerNotFound(u32),

    #[error("Class not found: `{0}`")]
    ClassNotFound(u32),

    #[error("Desired neuron count (`{desired_neuron_count}`) outnumbers available neuron count (`{available_neuron_count}`) in layer `{layer}`")]
    InsufficientNeuronCount { layer: u32, desired_neuron_count: u32, available_neuron_count: usize },

    #[error("Missing trajectory guide: `{0}`")]
    MissingTrajectoryGuide(String),
}

type DataLoaderResult<T> = Result<T, DataLoaderError>;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
pub struct Layer(u32);

impl Layer {
    pub fn new(layer: u32) -> Self {
        Layer(layer)
    }

    fn get_value(&self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Point {
    x: f64,
    y: f64,
    z: f64,
}

impl Point {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Point { x, y, z }
    }

    pub fn get_x(&self) -> f64 {
        self.x
    }

    pub fn get_y(&self) -> f64 {
        self.y
    }

    pub fn get_z(&self) -> f64 {
        self.z
    }

    fn find_closest_plane(&self, planes: &[Plane]) -> Plane {
        let mut closest_distance = f64::MAX;
        let mut closest_plane = planes[0].clone();

        for plane in planes {
            let plane_vertices = plane.get_vertices();
            let point_to_plane_v1_distance = (self.x - plane_vertices[0].get_x()).powf(2.0)
                + (self.y - plane_vertices[0].get_y()).powf(2.0)
                + (self.z - plane_vertices[0].get_z()).powf(2.0);
            let point_to_plane_v2_distance = (self.x - plane_vertices[1].get_x()).powf(2.0)
                + (self.y - plane_vertices[1].get_y()).powf(2.0)
                + (self.z - plane_vertices[1].get_z()).powf(2.0);
            let point_to_plane_v3_distance = (self.x - plane_vertices[2].get_x()).powf(2.0)
                + (self.y - plane_vertices[2].get_y()).powf(2.0)
                + (self.z - plane_vertices[2].get_z()).powf(2.0);
            let point_to_plane_distance = point_to_plane_v1_distance + point_to_plane_v2_distance + point_to_plane_v3_distance;

            if point_to_plane_distance < closest_distance {
                closest_distance = point_to_plane_distance;
                closest_plane = plane.clone();
            }
        }

        closest_plane
    }

    fn calculate_angle_from(&self, plane: &Plane) -> f64 {
        let plane_vertices = plane.get_vertices();
        let plane_normal = plane.get_normal();
        let random_plane_vertex_to_point = [self.x - plane_vertices[0].get_x(), self.y - plane_vertices[0].get_y(), self.z - plane_vertices[0].get_z()];
        let dot_product = calculate_dot_product(&plane_normal, &random_plane_vertex_to_point);
        let plane_normal_size = calculate_magnitude(&plane_normal);
        let random_plane_vertex_to_point_size = calculate_magnitude(&random_plane_vertex_to_point);
        let angle_cos = dot_product / (plane_normal_size * random_plane_vertex_to_point_size);
        let angle_cos = angle_cos.clamp(-1.0, 1.0);
        let angle_in_radians = angle_cos.acos();
        let angle_in_radians = std::f64::consts::FRAC_PI_2 - angle_in_radians;

        angle_in_radians.to_degrees()
    }
}

#[derive(Clone, Copy)]
pub struct Plane {
    coefficients: [f64; 4],
    vertices: [Point; 3],
}

impl Plane {
    fn new(coefficients: [f64; 4], vertices: [Point; 3]) -> Self {
        Plane { coefficients, vertices }
    }

    fn get_coefficients(&self) -> [f64; 4] {
        self.coefficients
    }

    fn get_vertices(&self) -> [Point; 3] {
        self.vertices
    }

    fn get_normal(&self) -> [f64; 3] {
        [self.coefficients[0], self.coefficients[1], self.coefficients[2]]
    }
}

#[derive(Clone, Copy, Deserialize, Eq, Hash, PartialEq)]
pub struct Class(u32);

impl Class {
    fn new(class: u32) -> Self {
        Class(class)
    }

    pub fn get_value(&self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Deserialize)]
pub struct Count(u32);

impl Count {
    fn new(count: u32) -> Self {
        Count(count)
    }

    fn get_value(&self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Deserialize)]
pub struct Volume(f64);

impl Volume {
    fn new(volume: f64) -> Self {
        Volume(volume)
    }

    pub fn get_value(&self) -> f64 {
        self.0
    }
}

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
pub struct Id(u32);

impl Id {
    fn new(id: u32) -> Self {
        Id(id)
    }

    pub fn get_value(&self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy)]
pub struct Neuron {
    id: Id,
    class: Class,
    point: Point,
}

// To be able to compare equality of two neurons
impl PartialEq for Neuron {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Neuron {}

// To be able to set neurons as HashMap keys
impl Hash for Neuron {
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        self.id.get_value().hash(hasher);
    }
}

// To be able to get neurons as HashMap keys
impl Borrow<Id> for Neuron {
    fn borrow(&self) -> &Id {
        &self.id
    }
}

impl Neuron {
    fn new(id: Id, class: Class, point: Point) -> Self {
        Neuron { id, class, point }
    }

    pub fn get_id(&self) -> Id {
        self.id
    }

    pub fn get_class(&self) -> Class {
        self.class
    }

    pub fn get_point(&self) -> Point {
        self.point
    }

    pub fn get_distance_from(&self, other: &Self) -> f64 {
        (self.point.get_x() - other.get_point().get_x()).powf(2.0)
            + (self.point.get_y() - other.get_point().get_y()).powf(2.0)
            + (self.point.get_z() - other.get_point().get_z()).powf(2.0)
    }

    pub fn get_intersection_point(
        &self,
        source_layer: Layer,
        connection_layer: Layer,
        trajectory_guides: &HashMap<String, Vec<Plane>>,
        baked_intersection_points_to_neurons: &HashMap<Id, (Vec<Point>, Vec<Plane>)>,
    ) -> Point {
        let mut correct_trajectory_guide_name: String = "".to_string();

        if source_layer.get_value() > connection_layer.get_value() {
            for (name, planes) in trajectory_guides {
                if name.chars().count() == 2 && name.chars().next().expect("Empty file name error").to_string() == connection_layer.get_value().to_string() {
                    correct_trajectory_guide_name = name.clone();
                    break;
                }
            }
        } else {
            for (name, planes) in trajectory_guides {
                if name.chars().count() == 2 && name.chars().next().expect("Empty file name error").to_string() == connection_layer.get_value().to_string() {
                    correct_trajectory_guide_name = name.clone();
                    break;
                }
            }
        }

        let intersection_points = baked_intersection_points_to_neurons.get(&self.id).unwrap().0.clone();
        let mut intersection_point = Point::new(0.0, 0.0, 0.0);

        if correct_trajectory_guide_name == "01".to_string() {
            intersection_point = intersection_points[0];
        } else if correct_trajectory_guide_name == "02".to_string() {
            intersection_point = intersection_points[1];
        }

        intersection_point
    }

    pub fn get_angle_from(
        &self,
        other: &Self,
        source_layer: Layer,
        connection_layer: Layer,
        trajectory_guides: &HashMap<String, Vec<Plane>>,
        baked_intersection_points_to_neurons: &HashMap<Id, (Vec<Point>, Vec<Plane>)>,
    ) -> f64 {
        let mut correct_trajectory_guide_name: String = "".to_string();

        if source_layer.get_value() > connection_layer.get_value() {
            for (name, planes) in trajectory_guides {
                if name.chars().count() == 2 && name.chars().next().expect("Empty file name error").to_string() == connection_layer.get_value().to_string() {
                    correct_trajectory_guide_name = name.clone();
                    break;
                }
            }
        } else {
            for (name, planes) in trajectory_guides {
                if name.chars().count() == 2 && name.chars().next().expect("Empty file name error").to_string() == connection_layer.get_value().to_string() {
                    correct_trajectory_guide_name = name.clone();
                    break;
                }
            }
        }

        let intersection_points = baked_intersection_points_to_neurons.get(&self.id).unwrap().0.clone();
        let intersection_planes = baked_intersection_points_to_neurons.get(&self.id).unwrap().1.clone();
        let mut intersection_point = Point::new(0.0, 0.0, 0.0);
        let mut intersection_plane = Plane::new([0.0; 4], [Point::new(0.0, 0.0, 0.0); 3]);
        if correct_trajectory_guide_name == "01".to_string() {
            intersection_point = intersection_points[0];
            intersection_plane = intersection_planes[0];
        } else if correct_trajectory_guide_name == "12".to_string() {
            intersection_point = intersection_points[1];
            intersection_plane = intersection_planes[1];
        }
        let target_point = other.get_point();
        let source_class = self.class;

        if source_class.get_value() == 1000 && connection_layer.get_value() == 2 {
            let second_closest_plane = intersection_planes[2];
            let vertex = second_closest_plane.get_vertices()[0];
            let intersection_to_guide_vector =
                vec![vertex.get_x() - intersection_point.get_x(), vertex.get_y() - intersection_point.get_y(), vertex.get_z() - intersection_point.get_z()];
            let intersection_to_target_vector = vec![
                target_point.get_x() - intersection_point.get_x(),
                target_point.get_y() - intersection_point.get_y(),
                target_point.get_z() - intersection_point.get_z(),
            ];
            let dot_product = calculate_dot_product(&intersection_to_guide_vector, &intersection_to_target_vector);
            let intersection_to_guide_vector_size = calculate_magnitude(&intersection_to_guide_vector);
            let intersection_to_target_vector_size = calculate_magnitude(&intersection_to_target_vector);
            let angle_cos = dot_product / (intersection_to_guide_vector_size * intersection_to_target_vector_size);
            let angle_cos = angle_cos.clamp(-1.0, 1.0);
            let angle_in_radians = angle_cos.acos();
            angle_in_radians.to_degrees()
        } else {
            let intersection_plane_normal_vector = if source_layer.get_value() < connection_layer.get_value() {
                vec![
                    -1.0 * intersection_plane.get_coefficients()[0],
                    -1.0 * intersection_plane.get_coefficients()[1],
                    -1.0 * intersection_plane.get_coefficients()[2],
                ]
            } else {
                vec![intersection_plane.get_coefficients()[0], intersection_plane.get_coefficients()[1], intersection_plane.get_coefficients()[2]]
            };
            let intersection_to_target_vector = vec![
                target_point.get_x() - intersection_point.get_x(),
                target_point.get_y() - intersection_point.get_y(),
                target_point.get_z() - intersection_point.get_z(),
            ];
            let dot_product = calculate_dot_product(&intersection_plane_normal_vector, &intersection_to_target_vector);
            let intersection_plane_normal_vector_size = calculate_magnitude(&intersection_plane_normal_vector);
            let intersection_to_target_vector_size = calculate_magnitude(&intersection_to_target_vector);
            let angle_cos = dot_product / (intersection_plane_normal_vector_size * intersection_to_target_vector_size);
            let angle_cos = angle_cos.clamp(-1.0, 1.0);
            let angle_in_radians = angle_cos.acos();
            angle_in_radians.to_degrees()
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
pub struct ConnectionProbability(f64);

impl ConnectionProbability {
    fn new(connection_probability: f64) -> Self {
        ConnectionProbability(connection_probability)
    }

    pub fn get_value(&self) -> f64 {
        self.0
    }
}

// Vectors are utilized instead of arrays to account for circuits with more than three layers.
#[derive(Default)]
pub struct Morphology {
    dendrite_locations: AtomicRefCell<Vec<bool>>,
    soma_locations: AtomicRefCell<Vec<bool>>,
    axon_locations: AtomicRefCell<Vec<bool>>,
}

impl Morphology {
    fn new() -> Self {
        Morphology {
            dendrite_locations: AtomicRefCell::new(Vec::new()),
            soma_locations: AtomicRefCell::new(Vec::new()),
            axon_locations: AtomicRefCell::new(Vec::new()),
        }
    }

    pub fn get_dendrite_locations(&self) -> Vec<bool> {
        self.dendrite_locations.borrow().clone()
    }

    pub fn get_soma_locations(&self) -> Vec<bool> {
        self.soma_locations.borrow().clone()
    }

    pub fn get_axon_locations(&self) -> Vec<bool> {
        self.axon_locations.borrow().clone()
    }

    fn add_dendrite_location(&mut self, is_dendrite_in_layer: bool) {
        self.dendrite_locations.borrow_mut().push(is_dendrite_in_layer);
    }

    fn add_soma_location(&mut self, is_soma_in_layer: bool) {
        self.soma_locations.borrow_mut().push(is_soma_in_layer);
    }

    fn add_axon_location(&mut self, is_axon_in_layer: bool) {
        self.axon_locations.borrow_mut().push(is_axon_in_layer);
    }
}

#[derive(Default)]
pub struct ArborDistances {
    dendritic_distances: AtomicRefCell<Vec<f64>>,
    axonal_distances: AtomicRefCell<Vec<f64>>,
}

impl ArborDistances {
    fn new() -> Self {
        ArborDistances { dendritic_distances: AtomicRefCell::new(Vec::new()), axonal_distances: AtomicRefCell::new(Vec::new()) }
    }

    pub fn get_dendritic_distances(&self) -> Vec<f64> {
        self.dendritic_distances.borrow().clone()
    }

    pub fn get_axonal_distances(&self) -> Vec<f64> {
        self.axonal_distances.borrow().clone()
    }

    fn add_dendritic_distance(&mut self, dendritic_distance: f64) {
        self.dendritic_distances.borrow_mut().push(dendritic_distance);
    }

    fn add_axonal_distance(&mut self, axonal_distance: f64) {
        self.axonal_distances.borrow_mut().push(axonal_distance);
    }
}

#[derive(Default)]
pub struct ArborAngles {
    dendritic_angles: AtomicRefCell<Vec<f64>>,
    axonal_angles: AtomicRefCell<Vec<f64>>,
}

impl ArborAngles {
    fn new() -> Self {
        ArborAngles { dendritic_angles: AtomicRefCell::new(Vec::new()), axonal_angles: AtomicRefCell::new(Vec::new()) }
    }

    pub fn get_dendritic_angles(&self) -> Vec<f64> {
        self.dendritic_angles.borrow().clone()
    }

    pub fn get_axonal_angles(&self) -> Vec<f64> {
        self.axonal_angles.borrow().clone()
    }

    fn add_dendritic_angle(&mut self, dendritic_angle: f64) {
        self.dendritic_angles.borrow_mut().push(dendritic_angle);
    }

    fn add_axonal_angle(&mut self, axonal_angle: f64) {
        self.axonal_angles.borrow_mut().push(axonal_angle);
    }
}

fn get_file_paths<P: AsRef<Path>>(dir_path: P) -> DataLoaderResult<Vec<PathBuf>> {
    let mut file_paths = Vec::new();

    let dir_path = dir_path.as_ref().to_path_buf();
    let entries = read_dir(&dir_path).map_err(|source| DataLoaderError::ReadDir { dir_path: dir_path.clone(), source: source })?;

    for entry in entries {
        let entry = entry.map_err(|source| DataLoaderError::ReadDirEntry { dir_path: dir_path.clone(), source: source })?;
        let entry_path = entry.path();

        if !entry_path.is_file() {
            continue;
        }

        let file_stem = entry_path.file_stem().ok_or_else(|| DataLoaderError::MissingFileStem(entry_path.clone()))?;
        let file_name = file_stem.to_str().ok_or_else(|| DataLoaderError::InvalidUnicode(entry_path.clone()))?;
        let first_char = file_name.chars().next().ok_or_else(|| DataLoaderError::EmptyFileName(entry_path.clone()))?;

        if first_char == '.' {
            continue;
        }

        file_paths.push(entry_path);
    }

    Ok(file_paths)
}

#[derive(Deserialize)]
struct CsvPlaneData {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    v1x: f64,
    v1y: f64,
    v1z: f64,
    v2x: f64,
    v2y: f64,
    v2z: f64,
    v3x: f64,
    v3y: f64,
    v3z: f64,
}

fn load_filtering_planes(dir_path: &str) -> DataLoaderResult<HashMap<Layer, HashMap<bool, Vec<Plane>>>> {
    let mut filtering_planes: HashMap<Layer, HashMap<bool, Vec<Plane>>> = HashMap::new();

    let file_paths = get_file_paths(dir_path)?;

    for file_path in file_paths {
        let file_stem = file_path.file_stem().ok_or_else(|| DataLoaderError::MissingFileStem(file_path.clone()))?;
        let file_name = file_stem.to_str().ok_or_else(|| DataLoaderError::InvalidUnicode(file_path.clone()))?;
        let file_chars: Vec<char> = file_name.chars().collect();

        let reader_builder = ReaderBuilder::new();
        let mut reader =
            reader_builder.from_path(&file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.clone(), source: source })?;

        for record in reader.deserialize() {
            let csv_plane_data: CsvPlaneData = record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.clone(), source: source })?;
            let coefficients = [csv_plane_data.a, csv_plane_data.b, csv_plane_data.c, csv_plane_data.d];
            let vertex_1 = Point::new(csv_plane_data.v1x, csv_plane_data.v1y, csv_plane_data.v1z);
            let vertex_2 = Point::new(csv_plane_data.v2x, csv_plane_data.v2y, csv_plane_data.v2z);
            let vertex_3 = Point::new(csv_plane_data.v3x, csv_plane_data.v3y, csv_plane_data.v3z);
            let vertices = [vertex_1, vertex_2, vertex_3];
            let plane = Plane::new(coefficients, vertices);

            for (index, file_char) in file_chars.iter().enumerate() {
                let file_char = file_char.to_digit(10).ok_or_else(|| DataLoaderError::InvalidChar(*file_char))?;
                let layer = Layer::new(file_char);
                let is_plane_normal_facing_layer = true;
                if index == 0 {
                    filtering_planes.entry(layer).or_default().entry(is_plane_normal_facing_layer).or_default().push(plane);
                } else {
                    filtering_planes.entry(layer).or_default().entry(!is_plane_normal_facing_layer).or_default().push(plane);
                }
            }
        }
    }

    Ok(filtering_planes)
}

pub fn calculate_dot_product(vector_1: &[f64], vector_2: &[f64]) -> f64 {
    let pairs: Vec<(&f64, &f64)> = vector_1.iter().zip(vector_2.iter()).collect();
    let dot_product = pairs.iter().fold(0.0, |mut total, next| {
        total += next.0 * next.1;
        total
    });

    dot_product
}

pub fn calculate_magnitude(vector: &[f64]) -> f64 {
    (vector[0].powf(2.0) + vector[1].powf(2.0) + vector[2].powf(2.0)).sqrt()
}

pub fn filter_and_group_points(filtering_planes_dir: &str, points_dir: &str) -> DataLoaderResult<HashMap<Layer, Vec<Point>>> {
    let filtered_and_grouped_points: Arc<Mutex<HashMap<Layer, Vec<Point>>>> = Arc::new(Mutex::new(HashMap::new()));

    let filtering_planes = load_filtering_planes(filtering_planes_dir)?;
    let points_file_paths = get_file_paths(points_dir)?;

    for file_path in points_file_paths {
        let file_stem = file_path.file_stem().ok_or_else(|| DataLoaderError::MissingFileStem(file_path.clone()))?;
        let file_name = file_stem.to_str().ok_or_else(|| DataLoaderError::InvalidUnicode(file_path.clone()))?;
        let file_chars: Vec<char> = file_name.chars().collect();
        let file_char = file_chars[0];

        let reader_builder = ReaderBuilder::new();
        let mut reader =
            reader_builder.from_path(&file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.clone(), source: source })?;
        let mut points = Vec::new();

        for record in reader.deserialize() {
            let point: Point = record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.clone(), source: source })?;
            points.push(point);
        }

        points.into_par_iter().try_for_each(|point| -> DataLoaderResult<()> {
            let file_char = file_char.to_digit(10).ok_or_else(|| DataLoaderError::InvalidChar(file_char))?;
            let layer = Layer::new(file_char);
            let layer_filtering_planes = filtering_planes.get(&layer).ok_or_else(|| DataLoaderError::MissingLayer(layer.get_value()))?;
            let mut is_point_inside_two_filtering_plane_sets = true;

            for (is_plane_normal_facing_layer, planes) in layer_filtering_planes {
                let closest_plane_to_point = point.find_closest_plane(planes);
                let point_to_plane_angle = point.calculate_angle_from(&closest_plane_to_point);
                let is_point_inside_one_filtering_plane_set =
                    if *is_plane_normal_facing_layer { point_to_plane_angle > 0.0 } else { point_to_plane_angle < 0.0 };
                is_point_inside_two_filtering_plane_sets = is_point_inside_two_filtering_plane_sets && is_point_inside_one_filtering_plane_set;
            }

            if is_point_inside_two_filtering_plane_sets {
                let mut filtered_and_grouped_points_guard = filtered_and_grouped_points.lock().unwrap();
                filtered_and_grouped_points_guard.entry(layer).or_default().push(point);
            }

            Ok(())
        });
    }

    let filtered_and_grouped_points = Arc::try_unwrap(filtered_and_grouped_points).unwrap().into_inner().unwrap();

    Ok(filtered_and_grouped_points)
}

#[derive(Deserialize)]
struct ClassCount {
    class: Class,
    count: Count,
}

pub fn load_classes_counts(file_path: &str, cut_volumes: Vec<Volume>, classes_layers: HashMap<Class, Layer>) -> DataLoaderResult<HashMap<Class, Count>> {
    let full_dg_volumes = [2.0749, 0.7873, 0.3281];
    let mut volume_ratios = [full_dg_volumes[0] / cut_volumes[0].get_value(), full_dg_volumes[1] / cut_volumes[1].get_value(), full_dg_volumes[2] / cut_volumes[2].get_value()]; 
    let mut classes_counts: HashMap<Class, Count> = HashMap::new();
    let mut corrected_classes_counts: HashMap<Class, Count> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let class_count: ClassCount = record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_counts.insert(class_count.class, class_count.count);
    }
    
    for (class, count) in classes_counts.iter() { 
        let correct_layer = classes_layers.get(class).unwrap().get_value();
        // ***
        // Remember to use safe conversion here.
        // ***
        let correct_count = (count.get_value() as f64 / volume_ratios[correct_layer as usize]) as u32;
        corrected_classes_counts.insert(*class, Count::new(correct_count));
    }


    Ok(corrected_classes_counts)
}

#[derive(Deserialize)]
struct CutVolume {
    volume: Volume,
}

pub fn load_cut_volumes(file_path: &str) -> DataLoaderResult<Vec<Volume>> {
    let mut cut_volumes: Vec<Volume> = Vec::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let cut_volume: CutVolume = record.map_err(|source| DataLoaderError::ReadCsvFileEntry {file_path: file_path.into(), source: source })?;
        cut_volumes.push(cut_volume.volume);
    }

    Ok(cut_volumes)
}

#[derive(Deserialize)]
struct ClassLayer {
    class: Class,
    layer: Layer,
}

pub fn load_classes_layers(file_path: &str) -> DataLoaderResult<HashMap<Class, Layer>> {
    let mut classes_layers: HashMap<Class, Layer> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let class_layer: ClassLayer = record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_layers.insert(class_layer.class, class_layer.layer);
    }

    Ok(classes_layers)
}

pub fn reverse_classes_layers(classes_layers: HashMap<Class, Layer>) -> DataLoaderResult<HashMap<Layer, Vec<Class>>> {
    let mut layers_classes: HashMap<Layer, Vec<Class>> = HashMap::new();

    for (class, layer) in classes_layers {
        layers_classes.entry(layer).or_default().push(class);
    }

    Ok(layers_classes)
}

pub fn group_neurons_by_class(
    filtered_and_grouped_points: &HashMap<Layer, Vec<Point>>,
    classes_counts: &HashMap<Class, Count>,
    layers_classes: &HashMap<Layer, Vec<Class>>,
    rng: &mut ThreadRng,
    variation_ratio_threshold: f64,
) -> DataLoaderResult<HashMap<Class, Vec<Neuron>>> {
    let mut grouped_neurons_by_class: HashMap<Class, Vec<Neuron>> = HashMap::new();

    let mut neuron_id_counter = 0;

    for (layer, points) in filtered_and_grouped_points {
        let available_neurons_count = points.len();
        let mut random_indices: Vec<usize> = (0..available_neurons_count).collect();
        random_indices.shuffle(rng);
        let layer_classes = layers_classes.get(layer).ok_or_else(|| DataLoaderError::LayerNotFound(layer.get_value()))?;

        // Check existence of sufficient number of neurons
        let mut desired_neurons_count: u32 = 0;
        for class in layer_classes {
            let class_count = classes_counts.get(class).ok_or_else(|| DataLoaderError::ClassNotFound(class.get_value()))?;
            desired_neurons_count += class_count.get_value();
            // ***
            // Remember to use safe conversion here.
            // ***
            let max_variation_ratio = 0.1;
            let variation_amount = (desired_neurons_count as f64 * max_variation_ratio) as u32; 
            desired_neurons_count += variation_amount;
        }
        if desired_neurons_count as usize > available_neurons_count {
            return Err(DataLoaderError::InsufficientNeuronCount {
                layer: layer.get_value(),
                desired_neuron_count: desired_neurons_count,
                available_neuron_count: available_neurons_count,
            });
        }
        // Check existence of sufficient number of neurons

        let mut index_boundary: usize = 0;
        for class in layer_classes {
            let class_count = classes_counts.get(class).ok_or_else(|| DataLoaderError::ClassNotFound(class.get_value()))?;
            let mut class_count = class_count.get_value() as usize;
            
            let variation_ratio = rng.random_range(-variation_ratio_threshold..variation_ratio_threshold);
            let variation_amount = (class_count as f64 * variation_ratio) as isize;
            //dbg!(class_count);
            if variation_amount >= 0 {
                class_count = class_count.saturating_add(variation_amount as usize);
            } else {
                class_count = class_count.saturating_sub(variation_amount.unsigned_abs());
            }
            //dbg!(class_count);
            
            let class_indices = index_boundary..(index_boundary + class_count);
            index_boundary += class_count;

            for index in class_indices {
                let neuron_id = Id::new(neuron_id_counter);
                neuron_id_counter += 1;
                let neuron_class = *class;
                let neuron_point = points[random_indices[index]];
                let neuron = Neuron::new(neuron_id, neuron_class, neuron_point);
                grouped_neurons_by_class.entry(neuron_class).or_default().push(neuron);
            }
        }
    }

    Ok(grouped_neurons_by_class)
}

#[derive(Deserialize)]
struct ClassConnectivity {
    source_class: Class,
    target_class: Class,
}

pub fn load_classes_connectivities(file_path: &str) -> DataLoaderResult<HashMap<Class, HashSet<Class>>> {
    let mut classes_connectivies: HashMap<Class, HashSet<Class>> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let class_connectivity: ClassConnectivity =
            record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_connectivies.entry(class_connectivity.source_class).or_default().insert(class_connectivity.target_class);
    }

    Ok(classes_connectivies)
}

#[derive(Deserialize)]
struct ClassConnectionProbability {
    source_class: Class,
    target_class: Class,
    connection_probability: ConnectionProbability,
}

pub fn load_classes_connection_probabilities(file_path: &str) -> DataLoaderResult<HashMap<Class, HashMap<Class, ConnectionProbability>>> {
    let mut classes_connection_probabilities: HashMap<Class, HashMap<Class, ConnectionProbability>> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let class_connection_probability: ClassConnectionProbability =
            record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_connection_probabilities
            .entry(class_connection_probability.source_class)
            .or_default()
            .insert(class_connection_probability.target_class, class_connection_probability.connection_probability);
    }

    Ok(classes_connection_probabilities)
}

#[derive(Deserialize)]
struct ClassLayerMorphology {
    class: Class,
    layer: Layer,
    is_dendrite_in_layer: bool,
    is_soma_in_layer: bool,
    is_axon_in_layer: bool,
}

pub fn load_classes_morphologies(file_path: &str) -> DataLoaderResult<HashMap<Class, Morphology>> {
    let mut classes_morphologies: HashMap<Class, Morphology> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    // Each record reads a single layer data
    for record in reader.deserialize() {
        let class_layer_morphology: ClassLayerMorphology =
            record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_morphologies.entry(class_layer_morphology.class).or_default().add_dendrite_location(class_layer_morphology.is_dendrite_in_layer);
        classes_morphologies.entry(class_layer_morphology.class).or_default().add_soma_location(class_layer_morphology.is_soma_in_layer);
        classes_morphologies.entry(class_layer_morphology.class).or_default().add_axon_location(class_layer_morphology.is_axon_in_layer);
    }

    Ok(classes_morphologies)
}

#[derive(Deserialize)]
struct ClassLayerArborDistance {
    class: Class,
    layer: Layer,
    dendritic_distance: f64,
    axonal_distance: f64,
}

pub fn load_classes_arbor_distances(file_path: &str) -> DataLoaderResult<HashMap<Class, ArborDistances>> {
    let mut classes_arbor_distances: HashMap<Class, ArborDistances> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let class_layer_arbor_distance: ClassLayerArborDistance =
            record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_arbor_distances.entry(class_layer_arbor_distance.class).or_default().add_dendritic_distance(class_layer_arbor_distance.dendritic_distance);
        classes_arbor_distances.entry(class_layer_arbor_distance.class).or_default().add_axonal_distance(class_layer_arbor_distance.axonal_distance);
    }

    Ok(classes_arbor_distances)
}

#[derive(Deserialize)]
struct ClassLayerArborAngle {
    class: Class,
    layer: Layer,
    dendritic_angle: f64,
    axonal_angle: f64,
}

pub fn load_classes_arbor_angles(file_path: &str) -> DataLoaderResult<HashMap<Class, ArborAngles>> {
    let mut classes_arbor_angles: HashMap<Class, ArborAngles> = HashMap::new();

    let reader_builder = ReaderBuilder::new();
    let mut reader = reader_builder.from_path(file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.into(), source: source })?;

    for record in reader.deserialize() {
        let class_layer_arbor_angle: ClassLayerArborAngle =
            record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.into(), source: source })?;
        classes_arbor_angles.entry(class_layer_arbor_angle.class).or_default().add_dendritic_angle(class_layer_arbor_angle.dendritic_angle);
        classes_arbor_angles.entry(class_layer_arbor_angle.class).or_default().add_axonal_angle(class_layer_arbor_angle.axonal_angle);
    }

    Ok(classes_arbor_angles)
}

pub fn load_trajectory_guides(dir_path: &str) -> DataLoaderResult<HashMap<String, Vec<Plane>>> {
    let mut trajectory_guides: HashMap<String, Vec<Plane>> = HashMap::new();
    let file_paths = get_file_paths(dir_path)?;

    for file_path in file_paths {
        let reader_builder = ReaderBuilder::new();
        let mut reader =
            reader_builder.from_path(&file_path).map_err(|source| DataLoaderError::ReadCsvFile { file_path: file_path.clone(), source: source })?;

        for record in reader.deserialize() {
            let csv_plane_data: CsvPlaneData = record.map_err(|source| DataLoaderError::ReadCsvFileEntry { file_path: file_path.clone(), source: source })?;
            let coefficients = [csv_plane_data.a, csv_plane_data.b, csv_plane_data.c, csv_plane_data.d];
            let vertex_1 = Point::new(csv_plane_data.v1x, csv_plane_data.v1y, csv_plane_data.v1z);
            let vertex_2 = Point::new(csv_plane_data.v2x, csv_plane_data.v2y, csv_plane_data.v2z);
            let vertex_3 = Point::new(csv_plane_data.v3x, csv_plane_data.v3y, csv_plane_data.v3z);
            let vertices = [vertex_1, vertex_2, vertex_3];
            let plane = Plane::new(coefficients, vertices);
            let file_stem = file_path.file_stem().ok_or_else(|| DataLoaderError::MissingFileStem(file_path.clone()))?;
            let file_name = file_stem.to_str().ok_or_else(|| DataLoaderError::InvalidUnicode(file_path.clone()))?;
            trajectory_guides.entry(file_name.to_string()).or_default().push(plane);
        }
    }

    Ok(trajectory_guides)
}

// Find the intersection of a plane with the perpendicular dropped from a given point
fn find_plane_to_perpendicular_from_point_intersection(plane: Plane, point: Point) -> Point {
    let numerator = -1.0
        * (plane.get_coefficients()[0] * point.get_x()
            + plane.get_coefficients()[1] * point.get_y()
            + plane.get_coefficients()[2] * point.get_z()
            + plane.get_coefficients()[3]);
    let denominator = (plane.get_coefficients()[0].powf(2.0) + plane.get_coefficients()[1].powf(2.0) + plane.get_coefficients()[2].powf(2.0));
    let normal_projection_distance = numerator / denominator;
    let intersection_point_x = point.get_x() + plane.get_coefficients()[0] * normal_projection_distance;
    let intersection_point_y = point.get_y() + plane.get_coefficients()[1] * normal_projection_distance;
    let intersection_point_z = point.get_z() + plane.get_coefficients()[2] * normal_projection_distance;
    Point::new(intersection_point_x, intersection_point_y, intersection_point_z)
}

pub fn bake_intersection_points_to_neurons(
    grouped_neurons_by_class: &HashMap<Class, Vec<Neuron>>,
    trajectory_guides: &HashMap<String, Vec<Plane>>,
) -> DataLoaderResult<HashMap<Id, (Vec<Point>, Vec<Plane>)>> {
    let baked_intersection_points_to_neurons: Mutex<HashMap<Id, (Vec<Point>, Vec<Plane>)>> = Mutex::new(HashMap::new());

    for (_, neurons) in grouped_neurons_by_class.iter() {
        neurons.par_iter().for_each(|neuron| {
            let point = neuron.get_point();
            let trajectory_guide_01 = trajectory_guides.get("01").ok_or_else(|| DataLoaderError::MissingTrajectoryGuide("01".to_string())).unwrap();
            let trajectory_guide_12 = trajectory_guides.get("12").ok_or_else(|| DataLoaderError::MissingTrajectoryGuide("12".to_string())).unwrap();
            let trajectory_guide_1000 = trajectory_guides.get("1000").ok_or_else(|| DataLoaderError::MissingTrajectoryGuide("1000".to_string())).unwrap();
            let closest_plane_in_01 = point.find_closest_plane(&trajectory_guide_01);
            let closest_plane_in_12 = point.find_closest_plane(&trajectory_guide_12);
            let closest_plane_in_1000 = point.find_closest_plane(&trajectory_guide_1000);
            let intersection_point_01 = find_plane_to_perpendicular_from_point_intersection(closest_plane_in_01, point);
            let intersection_point_12 = find_plane_to_perpendicular_from_point_intersection(closest_plane_in_12, point);
            let intersection_point_1000 = find_plane_to_perpendicular_from_point_intersection(closest_plane_in_1000, point);
            let closest_points = vec![intersection_point_01, intersection_point_12, intersection_point_1000];
            let closest_planes = vec![closest_plane_in_01, closest_plane_in_12, closest_plane_in_1000];
            let mut baked_map = baked_intersection_points_to_neurons.lock().unwrap();
            baked_map.insert(neuron.get_id(), (closest_points, closest_planes));
        });
    }

    Ok(Mutex::into_inner(baked_intersection_points_to_neurons).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Match the full dentate gyrus volumes so the CSV neuron counts are unchanged.
    fn full_cut_volumes() -> Vec<Volume> {
        vec![Volume::new(2.0749), Volume::new(0.7873), Volume::new(0.3281)]
    }

    // A positive threshold avoids an empty random_range. The fixture counts
    // are all below 10, so variation truncates to zero at this threshold.
    const TEST_VARIATION_RATIO_THRESHOLD: f64 = 0.1;

    #[test]
    fn test_get_file_paths() {
        let expected_result_case_a: Vec<PathBuf> = vec![];
        assert_eq!(get_file_paths("tests/get_file_paths/a").unwrap(), expected_result_case_a);

        let expected_result_case_b = vec![PathBuf::from("tests/get_file_paths/b/file.txt")];
        assert_eq!(get_file_paths("tests/get_file_paths/b").unwrap(), expected_result_case_b);

        let expected_result_case_c = vec![PathBuf::from("tests/get_file_paths/c/file")];
        assert_eq!(get_file_paths("tests/get_file_paths/c").unwrap(), expected_result_case_c);
    }

    #[test]
    fn test_filter_and_group_points() {
        let filtering_planes_dir_a = "tests/filter_and_group_points/a/filtering_planes";
        let points_dir_a = "tests/filter_and_group_points/a/points";
        let filtered_and_grouped_points_a = filter_and_group_points(filtering_planes_dir_a, points_dir_a).unwrap();
        let mut points_count_a = 0;
        for (_, points) in filtered_and_grouped_points_a {
            points_count_a += points.len();
        }
        let expected_result_case_a = 4;
        assert_eq!(points_count_a, expected_result_case_a);

        let filtering_planes_dir_b = "tests/filter_and_group_points/b/filtering_planes";
        let points_dir_b = "tests/filter_and_group_points/b/points";
        let filtered_and_grouped_points_b = filter_and_group_points(filtering_planes_dir_b, points_dir_b).unwrap();
        let mut points_count_b = 0;
        for (_, points) in filtered_and_grouped_points_b {
            points_count_b += points.len();
        }
        let expected_result_case_b = 6;
        assert_eq!(points_count_b, expected_result_case_b);

        let filtering_planes_dir_c = "tests/filter_and_group_points/c/filtering_planes";
        let points_dir_c = "tests/filter_and_group_points/c/points";
        let filtered_and_grouped_points_c = filter_and_group_points(filtering_planes_dir_c, points_dir_c).unwrap();
        let mut points_count_c = 0;
        for (_, points) in filtered_and_grouped_points_c {
            points_count_c += points.len();
        }
        let expected_result_case_c = 4;
        assert_eq!(points_count_c, expected_result_case_c);
    }

    #[test]
    fn test_group_neurons_by_class() {
        let mut rng = rng();

        let filtering_planes_dir_a = "tests/group_neurons_by_class/a/filtering_planes";
        let points_dir_a = "tests/group_neurons_by_class/a/points";
        let filtered_and_grouped_points_a = filter_and_group_points(filtering_planes_dir_a, points_dir_a).unwrap();
        let classes_layers_a = load_classes_layers("tests/group_neurons_by_class/a/classes_layers.csv").unwrap();
        let classes_counts_a = load_classes_counts(
            "tests/group_neurons_by_class/a/classes_counts.csv",
            full_cut_volumes(),
            classes_layers_a.clone(),
        )
        .unwrap();
        let layers_classes_a = reverse_classes_layers(classes_layers_a).unwrap();
        let grouped_neurons_by_class_a = group_neurons_by_class(
            &filtered_and_grouped_points_a,
            &classes_counts_a,
            &layers_classes_a,
            &mut rng,
            TEST_VARIATION_RATIO_THRESHOLD,
        )
        .unwrap();
        for (class, neurons) in grouped_neurons_by_class_a {
            assert_eq!(neurons.len(), classes_counts_a.get(&class).unwrap().get_value() as usize);
        }

        let filtering_planes_dir_b = "tests/group_neurons_by_class/b/filtering_planes";
        let points_dir_b = "tests/group_neurons_by_class/b/points";
        let filtered_and_grouped_points_b = filter_and_group_points(filtering_planes_dir_b, points_dir_b).unwrap();
        let classes_layers_b = load_classes_layers("tests/group_neurons_by_class/b/classes_layers.csv").unwrap();
        let classes_counts_b = load_classes_counts(
            "tests/group_neurons_by_class/b/classes_counts.csv",
            full_cut_volumes(),
            classes_layers_b.clone(),
        )
        .unwrap();
        let layers_classes_b = reverse_classes_layers(classes_layers_b).unwrap();
        let grouped_neurons_by_class_b = group_neurons_by_class(
            &filtered_and_grouped_points_b,
            &classes_counts_b,
            &layers_classes_b,
            &mut rng,
            TEST_VARIATION_RATIO_THRESHOLD,
        )
        .unwrap();
        for (class, neurons) in grouped_neurons_by_class_b {
            assert_eq!(neurons.len(), classes_counts_b.get(&class).unwrap().get_value() as usize);
        }
    }

    #[test]
    fn test_bake_intersection_points_to_neurons() {
        let mut rng = rng();

        let expected_result_case_a = Point::new(0.0, 0.0, 1.0);
        let filtering_planes_dir_a = "tests/bake_intersection_points_to_neurons/a/filtering_planes";
        let points_dir_a = "tests/bake_intersection_points_to_neurons/a/points";
        let filtered_and_grouped_points_a = filter_and_group_points(filtering_planes_dir_a, points_dir_a).unwrap();
        let classes_layers_a = load_classes_layers("tests/bake_intersection_points_to_neurons/a/classes_layers.csv").unwrap();
        let classes_counts_a = load_classes_counts(
            "tests/bake_intersection_points_to_neurons/a/classes_counts.csv",
            full_cut_volumes(),
            classes_layers_a.clone(),
        )
        .unwrap();
        let layers_classes_a = reverse_classes_layers(classes_layers_a).unwrap();
        let grouped_neurons_by_class_a = group_neurons_by_class(
            &filtered_and_grouped_points_a,
            &classes_counts_a,
            &layers_classes_a,
            &mut rng,
            TEST_VARIATION_RATIO_THRESHOLD,
        )
        .unwrap();
        let trajectory_guides_a = load_trajectory_guides("tests/bake_intersection_points_to_neurons/a/trajectory_guides").unwrap();
        let baked_intersection_points_to_neurons_a = bake_intersection_points_to_neurons(&grouped_neurons_by_class_a, &trajectory_guides_a).unwrap();
        assert_eq!(baked_intersection_points_to_neurons_a.get(&Id::new(0)).unwrap().0[0], expected_result_case_a);
    }
}
