use sp1_build::{build_program_with_args, BuildArgs};

fn main() {
    // Forward the selected backend to the guest so it matches the host.
    let mut features = Vec::new();
    for (env, feature) in [
        ("CARGO_FEATURE_BACKEND_RSDD", "backend-rsdd"),
        ("CARGO_FEATURE_BACKEND_OXIDD", "backend-oxidd"),
        ("CARGO_FEATURE_BACKEND_CUDD", "backend-cudd"),
        ("CARGO_FEATURE_BACKEND_SYLVAN", "backend-sylvan"),
        ("CARGO_FEATURE_RSDD_LRU", "rsdd-lru"),
        ("CARGO_FEATURE_RSDD_STD_HASH", "rsdd-std-hash"),
    ] {
        if std::env::var_os(env).is_some() {
            features.push(feature.to_string());
        }
    }
    build_program_with_args(
        "../client",
        BuildArgs { features, no_default_features: true, ..Default::default() },
    );
}
