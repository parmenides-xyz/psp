use std::marker::PhantomData;

use sp1_sdk::{env::EnvProver, Prover};

use crate::ExecutionHooks;

pub trait ExecutorComponents {
    type Prover: Prover + 'static;

    type Hooks: ExecutionHooks;
}

#[derive(Debug, Default)]
pub struct PluckExecutorComponents<H, P = EnvProver> {
    phantom: PhantomData<(H, P)>,
}

impl<H, P> ExecutorComponents for PluckExecutorComponents<H, P>
where
    H: ExecutionHooks,
    P: Prover + 'static,
{
    type Prover = P;

    type Hooks = H;
}
