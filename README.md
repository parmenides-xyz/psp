# Pluck Succinct Processor (PSP)

PSP is a minimal implementation of generating zero-knowledge proofs of [Pluck programs](https://github.com/pluck-lang/hybrid-pluck) using [SP1](https://github.com/succinctlabs/sp1).

## Overview

PSP is designed to generate zero-knowledge proofs of Pluck programs using components from [Pluck](https://github.com/pluck-lang/hybrid-pluck) and [SP1](https://github.com/succinctlabs/sp1). The host CLI prepares the program for execution, and the client runs inference inside the zkVM, committing the program and its inference results.

The repository is organized into the following directories:

* `bin/client`: Program that runs inside the zkVM
* `bin/host`: CLI to prepare the proving process
* `crates`: Components like the host and client executors

## Usage

Install [Rust](https://www.rust-lang.org/tools/install) and [SP1](https://docs.succinct.xyz/docs/sp1/getting-started/install) to build the client program.

### Installing the CLI

In the root directory of this repository, run:

```sh
sp1up -v v6.10.0
cargo +stable install --locked --path bin/host --features cycle-tracking
```

### Running the CLI

```sh
SP1_PROVER=light psp --filename examples/coin_and.pluck
```

### Generating proofs

Generate and verify a compressed proof using the `--prove` argument:

```sh
SP1_PROVER=cpu psp --filename examples/coin_and.pluck --prove
```

### Run with GPU

On a Linux machine with an NVIDIA GPU and CUDA, install the CLI with the CUDA feature:

```sh
cargo +stable install --locked --path bin/host --features cycle-tracking,sp1-sdk/cuda
```

```sh
SP1_PROVER=cuda psp --filename examples/coin_and.pluck --prove
```

### Benchmarks

The benchmarks in our report use SP1 v6.10.0, Rust 1.95.0 and an NVIDIA H100. To select an alternative RSDD configuration, install the CLI with the corresponding feature:

```sh
cargo +stable install --locked --path bin/host --no-default-features --features cycle-tracking,sp1-sdk/cuda,rsdd-lru
```

The configurations are `backend-rsdd` (default), `rsdd-lru` and `rsdd-std-hash`. Run the CLI with `--benchmark` to report execution, proving, verification and native inference times:

```sh
SP1_PROVER=cuda psp --filename examples/diamond_network.pluck --prove --benchmark
```

Execution reports are appended to `report.csv`. Specify `--report-path` to use a different file. The benchmark timings are printed in nanoseconds.

For the scaling experiment, change the final query name and network argument in `examples/diamond_network.pluck` to the desired size (1, 5, 10, 25, 50, 100, 150 or 200). Run each configuration three times per workload after installation.

### Code guide

* [`bin/host/src/main.rs`](bin/host/src/main.rs): host CLI.
* [`bin/client/src/main.rs`](bin/client/src/main.rs): guest entry point.
* [`bin/host/build.rs`](bin/host/build.rs): guest compilation and backend selection.
* [`crates/executor/client/src/executor.rs`](crates/executor/client/src/executor.rs): Pluck inference.
* [`crates/executor/host/src/full_executor.rs`](crates/executor/host/src/full_executor.rs): proof generation and verification.
* [`bin/host/src/execute.rs`](bin/host/src/execute.rs): benchmark reports.
* [`psp-pluck`](https://github.com/parmenides-xyz/psp-pluck): cache selection in `src/discrete_factorizations/rsdd_impl.rs` and hash-map selection in `vendor/rsdd/src/builder/cache/all_app.rs`.

## Acknowledgments

This repository would not exist without:

* [Pluck](https://github.com/pluck-lang/hybrid-pluck)
* [SP1](https://github.com/succinctlabs/sp1)
