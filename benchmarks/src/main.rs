fn main() -> anyhow::Result<()> {
    benchmarks::cli::main(std::env::args_os().skip(1).collect())
}
