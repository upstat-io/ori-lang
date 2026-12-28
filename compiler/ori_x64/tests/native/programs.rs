//! Random programs with branches, loops, early exits and calls.

use ori_graph::{Graph, check};
use ori_passes::{Sequence, USUAL};
use ori_samples::{Outcome, Random, VARIABLES, to_graph, walk};

use crate::driver::{End, Seen, register_sets, run};

#[test]
fn random_programs_do_what_they_say() {
    let mut random = Random::default();
    let (mut graphs, mut runs, mut expected, mut programs) = (vec![], vec![], vec![], vec![]);
    while graphs.len() < 3_000 {
        let program = random.program(VARIABLES);
        let graph = to_graph(&program);
        check(&graph.view()).unwrap();
        for _ in 0..3 {
            let held = random.bytes();
            let (outcome, logged) = walk(&program, held, 2_000);
            let end = match outcome {
                Outcome::Result(result) => End::Result(result.into()),
                Outcome::Exit => End::Exit,
                Outcome::Endless => continue,
            };
            // The upper half of an argument's register can hold anything.
            runs.push((graphs.len(), held.map(|byte| u64::from(byte) | 0xABCD_EF01 << 32).to_vec()));
            expected.push(Seen { logged: logged.into_iter().map(u32::from).collect(), end });
        }
        graphs.push(graph);
        programs.push(program);
    }
    assert!(runs.len() > 5_000, "most programs end");

    let mut usual = Sequence::new(USUAL).unwrap();
    let pruned: Vec<Graph> = graphs.iter().map(|graph| usual.run(&graph.view()).to_owned()).collect();
    for (form, graphs) in [("as-built", &graphs), ("pruned", &pruned)] {
        for (set, registers) in register_sets() {
            let seen = run(&format!("programs-{form}-{set}"), graphs, &runs, &registers);
            for ((seen, expected), (function, arguments)) in seen.into_iter().zip(&expected).zip(&runs) {
                let seen = match seen.end {
                    End::Result(result) => Seen { end: End::Result(result & 0xFF), ..seen },
                    _ => seen,
                };
                assert_eq!(
                    seen,
                    *expected,
                    "{form}, registers: {set}, {arguments:x?}\n{:#?}\n{}",
                    programs[*function],
                    graphs[*function].view()
                );
            }
        }
    }
}
