//! A function as a tree, which is how the definitions in Lean have it.

use std::collections::HashMap;

use ori_graph::{GraphRef, Node, Number, Op, Region};

/// Values go by their numbers in the graph.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Function {
    pub context: Vec<u32>,
    pub parameters: Vec<u32>,
    pub body: Body,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Body {
    pub steps: Vec<Step>,
    pub results: Vec<u32>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    Plain { work: String, inputs: Vec<u32>, outputs: Vec<u32> },
    Choice { selector: u32, regions: Vec<Body>, outputs: Vec<u32> },
    Loop { variables: Vec<[u32; 3]>, body: Body },
}

impl Function {
    pub fn of(g: &GraphRef) -> Function {
        let arguments: Vec<u32> = g.args(GraphRef::ROOT).map(|value| value.0).collect();
        let (context, parameters) = arguments.split_at(g.context.len());
        Function { context: context.into(), parameters: parameters.into(), body: Body::of(g, GraphRef::ROOT) }
    }

    pub fn words(&self) -> String {
        let mut to = vec![];
        list(&mut to, &self.context);
        list(&mut to, &self.parameters);
        self.body.write(&mut to);
        to.join(" ")
    }

    pub fn read(words: &str) -> Function {
        let mut from = words.split(' ');
        let read =
            Function { context: numbers(&mut from), parameters: numbers(&mut from), body: Body::read(&mut from) };
        assert_eq!(from.next(), None, "the function goes on behind its end: {words}");
        read
    }

    /// The same function with its values numbered in the order in which they are made. So two functions are the same up to
    /// the numbers of their values exactly if these are equal.
    pub fn renumbered(&self) -> Function {
        let mut names = Names::default();
        let context = self.context.iter().map(|value| names.make(*value)).collect();
        let parameters = self.parameters.iter().map(|value| names.make(*value)).collect();
        Function { context, parameters, body: self.body.renumbered(&mut names) }
    }
}

#[derive(Default)]
struct Names(HashMap<u32, u32>);

impl Names {
    fn make(&mut self, value: u32) -> u32 {
        let next = self.0.len() as u32;
        *self.0.entry(value).or_insert(next)
    }

    fn all(&mut self, values: &[u32]) -> Vec<u32> {
        values.iter().map(|value| self.make(*value)).collect()
    }
}

impl Body {
    fn of(g: &GraphRef, region: Region) -> Body {
        let results = g.results(region).iter().map(|value| value.0).collect();
        Body { steps: g.nodes_in(region).map(|node| Step::of(g, node)).collect(), results }
    }

    fn renumbered(&self, names: &mut Names) -> Body {
        let steps = self.steps.iter().map(|step| step.renumbered(names)).collect();
        Body { steps, results: names.all(&self.results) }
    }

    fn write(&self, to: &mut Vec<String>) {
        for step in &self.steps {
            step.write(to);
        }
        to.push("gives".into());
        list(to, &self.results);
    }

    fn read<'w>(from: &mut impl Iterator<Item = &'w str>) -> Body {
        let mut steps = vec![];
        loop {
            match from.next().expect("a region has an end") {
                "gives" => return Body { steps, results: numbers(from) },
                word => steps.push(Step::read(word, from)),
            }
        }
    }
}

impl Step {
    fn of(g: &GraphRef, node: Node) -> Step {
        let inputs: Vec<u32> = g.inputs(node).iter().map(|value| value.0).collect();
        let outputs: Vec<u32> = g.outputs(node).map(|value| value.0).collect();
        let regions: Vec<Region> = g.regions_of(node).collect();
        match g.op(node) {
            Op::Gamma => {
                let regions = regions.into_iter().map(|region| Body::of(g, region)).collect();
                Step::Choice { selector: inputs[0], regions, outputs }
            }
            Op::Theta => {
                let arguments = g.args(regions[0]).map(|value| value.0);
                let variables = inputs.iter().zip(arguments).zip(&outputs);
                let variables = variables.map(|((input, argument), output)| [*input, argument, *output]).collect();
                Step::Loop { variables, body: Body::of(g, regions[0]) }
            }
            _ => Step::Plain { work: work(g, node), inputs, outputs },
        }
    }

    fn renumbered(&self, names: &mut Names) -> Step {
        match self {
            Step::Plain { work, inputs, outputs } => {
                Step::Plain { work: work.clone(), inputs: names.all(inputs), outputs: names.all(outputs) }
            }
            Step::Choice { selector, regions, outputs } => {
                let selector = names.make(*selector);
                let regions = regions.iter().map(|region| region.renumbered(names)).collect();
                Step::Choice { selector, regions, outputs: names.all(outputs) }
            }
            Step::Loop { variables, body } => {
                let starts: Vec<[u32; 2]> =
                    variables.iter().map(|[input, argument, _]| [names.make(*input), names.make(*argument)]).collect();
                let body = body.renumbered(names);
                let ends = variables.iter().map(|[.., output]| names.make(*output));
                let variables =
                    starts.iter().zip(ends).map(|([input, argument], output)| [*input, *argument, output]).collect();
                Step::Loop { variables, body }
            }
        }
    }

    fn write(&self, to: &mut Vec<String>) {
        match self {
            Step::Plain { work, inputs, outputs } => {
                to.extend(["plain".into(), work.clone()]);
                list(to, inputs);
                list(to, outputs);
            }
            Step::Choice { selector, regions, outputs } => {
                to.extend(["choice".into(), selector.to_string(), regions.len().to_string()]);
                regions.iter().for_each(|region| region.write(to));
                list(to, outputs);
            }
            Step::Loop { variables, body } => {
                to.extend(["loop".into(), variables.len().to_string()]);
                to.extend(variables.iter().flatten().map(u32::to_string));
                body.write(to);
            }
        }
    }

    fn read<'w>(word: &str, from: &mut impl Iterator<Item = &'w str>) -> Step {
        match word {
            "plain" => {
                let work = from.next().expect("a node does something");
                let more = match work {
                    "const" | "call" => 1,
                    "number" => 5,
                    _ => 0,
                };
                let work = [work].into_iter().chain(from.take(more)).collect::<Vec<_>>().join(" ");
                Step::Plain { work, inputs: numbers(from), outputs: numbers(from) }
            }
            "choice" => {
                let selector = number(from);
                let regions = (0..number(from)).map(|_| Body::read(from)).collect();
                Step::Choice { selector, regions, outputs: numbers(from) }
            }
            "loop" => {
                let variables = (0..number(from)).map(|_| std::array::from_fn(|_| number(from))).collect();
                Step::Loop { variables, body: Body::read(from) }
            }
            other => panic!("{other} is no part of a region"),
        }
    }
}

/// What a node does besides choosing and looping.
fn work(g: &GraphRef, node: Node) -> String {
    match g.op(node) {
        Op::Const => format!("const {}", g.constant(node).unwrap()),
        Op::Call => {
            let name = g.type_name[g.type_of(g.inputs(node)[0]).index()];
            format!("call {}", if name.is_none() { "nobody" } else { g.text_of(name) })
        }
        op @ (Op::Undef | Op::Tuple | Op::Abort) => op.name(),
        op => {
            let (of, result) = (g.number(g.inputs(node)[0]), g.number(g.output(node, 0)));
            format!("number {} {} {}", op.name(), type_words(of), type_words(result))
        }
    }
}

pub fn type_words(number: Number) -> String {
    format!("{:?} {}", number.kind, number.size).to_lowercase()
}

/// A list begins with the number of its entries.
fn list(to: &mut Vec<String>, entries: &[u32]) {
    to.push(entries.len().to_string());
    to.extend(entries.iter().map(u32::to_string));
}

fn number<'w>(from: &mut impl Iterator<Item = &'w str>) -> u32 {
    from.next().and_then(|word| word.parse().ok()).expect("a number stands here")
}

fn numbers<'w>(from: &mut impl Iterator<Item = &'w str>) -> Vec<u32> {
    (0..number(from)).map(|_| number(from)).collect()
}
