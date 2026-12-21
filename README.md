# Pluck Succinct Processor (PSP)

PSP is a minimal implementation of generating zero-knowledge proofs of [Pluck programs](https://github.com/pluck-lang/hybrid-pluck) using [SP1](https://github.com/succinctlabs/sp1).

## Overview

PSP is designed to generate zero-knowledge proofs of Pluck programs using components from [Pluck](https://github.com/pluck-lang/hybrid-pluck) and [SP1](https://github.com/succinctlabs/sp1). The host CLI prepares the program for execution, and the client runs inference inside the zkVM, committing the program and its inference results.

The repository is organized into the following directories:

* `bin/client`: Program that runs inside the zkVM
* `bin/host`: CLI to prepare the proving process
* `crates`: Components like the host and client executors

## Usage

```sh
sp1up -v v6.10.0
SP1_PROVER=light cargo run --release --features cycle-tracking -- --filename crates/executor/host/tests/fixtures/coin_and.pluck
cargo run --release -- --filename crates/executor/host/tests/fixtures/coin_and.pluck --prove
```

## Acknowledgments

This repository would not exist without:

* [Pluck](https://github.com/pluck-lang/hybrid-pluck)
* [SP1](https://github.com/succinctlabs/sp1)
