# Neuraloom

**A geometry-constrained structural connectivity simulator for the mouse dentate gyrus**

Neuraloom generates anatomically constrained, cell-type-specific neuronal networks of the mouse dentate gyrus (DG). It combines three-dimensional anatomical geometry with neuroanatomical parameters to investigate how regional variations in layer volume, neuronal population sizes and spatial organization shape intrinsic connectivity.

The simulator is written in Rust and supports multithreaded computation. It generates directed, binary connectivity graphs in GraphML format for subsequent analysis and visualization.

Neuraloom accompanies the manuscript:

> Khashayar Baghizadeh Hosseini, Pau Clusella and Mara Dierssen. *A data-driven computational model linking laminar volumes to septotemporal intrinsic connectivity of dentate gyrus.*

## Overview

The model integrates anatomical meshes derived from the Enhanced and Unified Mouse Brain Atlas with cell-type-specific neuroanatomical information from Hippocampome.org. It represents the molecular layer, granule cell layer and polymorphic layer (hilus) of the DG.

The simulation workflow comprises:

1. Loading preprocessed anatomical geometry and candidate neuronal positions.
2. Assigning neuronal somata to their corresponding anatomical layers, with population sizes scaled to the layer volumes.
3. Identifying potential connections using cell-type-specific connectivity, laminar distributions, arborization distances and directional constraints.
4. Generating connections probabilistically, with connection probabilities adjusted according to the number of geometrically eligible pairs.
5. Exporting the resulting structural network in GraphML format.

Neuraloom models structural connectivity rather than neuronal activity or synaptic dynamics. A directed edge represents the presence of a connection between a pair of neurons, not a count of individual synapses or a synaptic weight.

## Installation

Neuraloom is distributed as Rust source code. Install [Rust and Cargo](https://www.rust-lang.org/tools/install) and clone the repository:

```bash
git clone https://github.com/Khashayar-Baghizadeh/Neuraloom.git
cd Neuraloom
```

No precompiled executable or separate compilation step is required. Cargo resolves the dependencies declared in `Cargo.toml` (using the included `Cargo.lock`) and compiles the software in optimized release mode the first time you execute `cargo run --release`. Subsequent runs reuse the compiled executable if no rebuild is required. The shorthand `cargo run -r` is equivalent to `cargo run --release`.

To check the command-line options and version without loading simulation data:

```bash
cargo run --release -- --help
cargo run --release -- --version
```

For reproducible dependency resolution, use `cargo run --release --locked` in place of `cargo run --release`. This prevents Cargo from changing the dependency resolution recorded in `Cargo.lock`.

**Tested toolchain for Neuraloom v1.0.0:**

```text
rustc 1.97.1 (8bab26f4f 2026-07-14)
cargo 1.97.1 (c980f4866 2026-06-30)
```

## Source code and input files

The Rust source code is organized as follows:

```text
src/
├── main.rs                 # Command-line interface and simulation entry point
└── mods/
    ├── mod.rs
    ├── data_loader.rs      # Input loading and neuronal placement
    ├── connector.rs        # Connectivity eligibility and network generation
    └── graphml.rs          # GraphML export
```

Neuraloom always reads its inputs from a single directory, `data/`, relative to the working directory. To simulate a different anatomical section or the full dentate gyrus, replace the contents of `data/` with the corresponding complete set of input files. There is no model-name argument or fixed list of supported sections. Custom sections can be simulated using compatible preprocessed anatomical inputs. The active input directory must contain the following files and subdirectories:

```text
data/
├── classes_connectivities.csv
├── classes_connection_probabilities.csv
├── classes_morphologies.csv
├── classes_arbor_distances.csv
├── classes_arbor_angles.csv
├── classes_counts.csv
├── classes_layers.csv
├── cut_volumes.csv
├── guides/
├── planes/
└── points/
```

| Input | Description |
| --- | --- |
| `classes_connectivities.csv` | Permitted source–target neuronal type combinations. |
| `classes_connection_probabilities.csv` | Cell-type-specific connection probabilities. |
| `classes_morphologies.csv` | Laminar distributions of neuronal somata, dendrites and axons. |
| `classes_arbor_distances.csv` | Layer-specific maximum axonal and dendritic arborization distances. |
| `classes_arbor_angles.csv` | Layer-specific angular parameters for axonal and dendritic arborization. |
| `classes_counts.csv` | Reference neuronal population sizes used to derive segment-specific counts. |
| `classes_layers.csv` | Assignment of neuronal types to somatic layers. |
| `cut_volumes.csv` | Volumes of the anatomical layers in the section or full DG being simulated. |
| `guides/` | Geometric guide data for directional arbor constraints. |
| `planes/` | Anatomical boundary data used to filter candidate points. |
| `points/` | Candidate three-dimensional neuronal soma coordinates. |

Layer indices are `0` for the molecular layer, `1` for the granule cell layer and `2` for the polymorphic layer. Preserve the layer order and coordinate conventions of the supplied input data when editing parameters. Arborization distances are specified in micrometres and angular parameters in degrees.

## Downloading and selecting an anatomical dataset

Neuraloom can simulate the full DG, any of the supplied DG cuts, or another user-defined section with compatible input files. The simulation inputs, original simulation outputs, Blender models, Python analysis and figure-generation scripts are distributed separately in the publication dataset on Zenodo. The large input datasets are not included in the GitHub software repository or the archived software release.

**Publication dataset (including simulation inputs):** Zenodo DOI pending; the link will be added when the record is available.

The repository contains an initially empty `data/` directory, which is the only input directory read by Neuraloom. Once the dataset is available, download the input archive corresponding to your desired anatomical section from Zenodo before starting a simulation.

The publication dataset contains prepared inputs for:

- The full dentate gyrus.
- The 13-cut septotemporal segmentation used for the main analysis.
- The seven-cut segmentation used for the robustness analysis.

To select a dataset:

1. Download and extract the archive for the full DG or the selected cut from the Zenodo dataset record. Keep the extracted originals in a separate location so they can be reused.
2. From the root of your local Neuraloom repository, create `data/` if it does not exist. If it contains a previous dataset, back up any changes and remove the previous input files and subdirectories before copying the new ones.
3. Copy the **contents** of the selected dataset folder into `data/`, including the CSV files and the `guides/`, `planes/` and `points/` subdirectories.
4. Check that the input files are directly inside `data/` (for example, `data/classes_counts.csv` and `data/cut_volumes.csv`), not inside an additional folder such as `data/full/` or `data/cut_01/`.
5. Run Neuraloom from the repository root using the commands below.

This produces the following local layout after downloading the data:

```text
Neuraloom/
├── data/                       # Active input dataset copied from Zenodo
├── src/
├── Cargo.toml
├── Cargo.lock
└── README.md
```

Each active dataset must be internally consistent. In particular, use the layer volumes, boundary planes, candidate neuronal coordinates and trajectory guides for the same anatomical geometry and coordinate system. Do not mix the spatial files of different cuts or leave files from the previous cut in `guides/`, `planes/` or `points/`. The cell-type parameter tables can be copied unchanged when the same neuroanatomical parameters apply to each cut. Keep `classes_counts.csv` as the reference population counts, since Neuraloom scales these counts according to the supplied layer volumes.

For a custom cut, prepare the spatial input files in the same CSV formats and follow the layer, coordinate and unit conventions of the supplied datasets. Neuraloom does not perform the anatomical cutting operation itself.

## Running simulations

Run the following examples from the root of the repository, after preparing the active `data/` directory as described above.

| Argument | Description |
| --- | --- |
| `-n <number>` | Number of independent network realizations to generate. |
| `-o <directory>` | Output directory. If omitted, the current directory is used. |
| `-v <fraction>` | Maximum fractional variation in neuronal population sizes. Supply a positive value (for example, `0.05` corresponds to ±5%). |

### Quick start: generate three networks

With the dataset you want to simulate placed in `data/`, create the output directory and run:

```bash
mkdir -p output
cargo run --release -- -n 3 -o output/ -v 0.000001
```

Check that `output/dg_1.graphml`, `output/dg_2.graphml` and `output/dg_3.graphml` have been generated. For a single network, replace `-n 3` with `-n 1`.

### Baseline simulations

Generate 50 realizations with fixed baseline cell-type-specific population sizes. Use the small positive variation threshold used in the study, which results in no integer changes to the modeled population sizes in the study datasets:

```bash
mkdir -p results/cut_01_baseline
cargo run --release -- -n 50 -o results/cut_01_baseline -v 0.000001
```

Supply `-v` explicitly, including for baseline simulations; a zero-width random sampling interval is not supported by the current implementation.

### Heterogeneous-density simulations

With the same cut's input files in `data/`, generate 50 realizations with neuronal population sizes allowed to vary randomly by up to ±5%:

```bash
mkdir -p results/cut_01_heterogeneous
cargo run --release -- -n 50 -o results/cut_01_heterogeneous -v 0.05
```

### Full dentate gyrus

Replace the active `data/` contents with the full DG input dataset, following the selection instructions above, then run:

```bash
mkdir -p results/full
cargo run --release -- -n 1 -o results/full -v 0.000001
```

The output directory labels are examples only: they do not determine which anatomical section is simulated. The active files in `data/` determine the geometry. Use a separate output directory for each experiment to avoid overwriting networks from previous runs. Create the output directory before running the simulator.

## Output

Each realization is written to a GraphML file named `dg_1.graphml`, `dg_2.graphml`, and so on, in the specified output directory.

The graph contains directed connections and node attributes identifying the neuronal subtype and its three-dimensional position:

| Attribute | Description |
| --- | --- |
| `subtype` | Numerical neuronal cell-type identifier. |
| `x_coordinate` | Soma x coordinate. |
| `y_coordinate` | Soma y coordinate. |
| `z_coordinate` | Soma z coordinate. |

The neuronal layer can be recovered using the cell-type-to-layer mapping. Exported nodes are the neurons participating in at least one connection.

GraphML files can be analyzed using graph-analysis tools such as Python's [igraph](https://python.igraph.org/) or [NetworkX](https://networkx.org/) and visualized using compatible software.

## Reproducing the study

The manuscript compares connectivity across 13 partially overlapping, approximately isovolumetric septotemporal DG segments, with a second segmentation into seven larger segments for robustness analysis. It also examines sensitivity to variations in neuronal population sizes.

To reproduce the analysis:

1. Download the prepared input sets for the corresponding segmentation from the publication dataset on Zenodo.
2. For every model segment, copy its input files into `data/` and run the simulator using the baseline or heterogeneous-density parameters above, with a unique output directory.
3. Analyze the generated networks using in-degree and out-degree measures and the analysis scripts associated with the study.
4. Compare the resulting cell-type-specific and population-level connectivity statistics across segments.

The simulator uses stochastic neuronal assignment and connection sampling. Individual realizations can differ between executions; the analyses in the manuscript aggregate results across multiple realizations.

The separate publication dataset linked in the dataset selection section contains both the simulation input sets and the original simulation outputs, Blender models, Python analysis scripts and figure-generation materials. The archived software release and the publication dataset have separate DOIs and should be cited as distinct research outputs.

## Data sources

- **Anatomical geometry:** Chon U, Vanselow DJ, Cheng KC, Kim Y. *Enhanced and unified anatomical labeling for a common mouse brain atlas*. Nature Communications (2019). [DOI: 10.1038/s41467-019-13057-w](https://doi.org/10.1038/s41467-019-13057-w). Atlas meshes were accessed through the [BrainGlobe Atlas API](https://brainglobe.info/).
- **Neuroanatomical parameters:** [Hippocampome.org](https://hippocampome.org/), including neuronal population sizes, laminar distributions, arborization distances and connection probabilities. [DOI: 10.7554/eLife.90597](https://doi.org/10.7554/eLife.90597).
- **Supplementary connection probabilities:** Dyhrfjeld-Johnsen J et al. *Topological determinants of epileptogenesis in large-scale structural and functional models of the dentate gyrus derived from experimental data*. Journal of Neurophysiology (2007). [DOI: 10.1152/jn.00950.2006](https://doi.org/10.1152/jn.00950.2006).

Anatomical mesh preparation and segmentation were performed using Blender. The Rust simulator operates on the preprocessed spatial and neuroanatomical inputs rather than requiring Blender at runtime.

## Citation

If you use Neuraloom in a publication, please cite the accompanying manuscript and the corresponding archived software release. If you use the supplied simulation inputs or publication analysis materials, also cite the publication dataset using the DOI linked above.

**Manuscript:** Baghizadeh Hosseini K, Clusella P, Dierssen M. *A data-driven computational model linking laminar volumes to septotemporal intrinsic connectivity of dentate gyrus.*

**Software:** Baghizadeh Hosseini K, Clusella P, Dierssen M. *Neuraloom: a geometry-constrained dentate gyrus connectivity simulator*. Version 1.0.0. Zenodo. Version-specific Zenodo DOI pending archival of the GitHub release.

## License

Neuraloom is licensed under the [GNU General Public License, version 3](https://www.gnu.org/licenses/gpl-3.0.html) (GPL-3.0-only). See the LICENSE file for the full license text.

Third-party anatomical data and neuroanatomical resources remain subject to their respective licenses and terms of use; the software license does not override them.

## Authors and contact

- Khashayar Baghizadeh Hosseini — Centre for Genomic Regulation (CRG), Barcelona, Spain.
- Pau Clusella — Universitat Politècnica de Catalunya (UPC), Spain.
- Mara Dierssen — Centre for Genomic Regulation (CRG), Barcelona, Spain.

For questions about the software, please use the repository's Issues section. Scientific correspondence: pau.clusella@upc.edu and mara.dierssen@crg.eu.
