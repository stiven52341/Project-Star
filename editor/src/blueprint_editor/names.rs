//! What a blueprint offers to the nodes of its graphs: the variables they
//! read and write and the methods they call, to pick from instead of
//! typing them.

use star_blueprint::{Blueprint, Call, CallTarget, Literal};
use star_script::semantic::{VEC2_CLASS, VEC3_CLASS};

use super::library::EVENTS;
use crate::texts;

/// The names of a blueprint that nodes use.
pub(super) struct BlueprintNames {
    /// The class it extends, if any.
    pub(super) base: Option<String>,
    pub(super) variables: Vec<String>,
    /// Its own methods that nodes may call: not the events the engine
    /// calls itself (`start` calling `start` would never end).
    pub(super) methods: Vec<Call>,
}

impl BlueprintNames {
    pub(super) fn of(blueprint: &Blueprint) -> Self {
        Self {
            base: blueprint.extends.clone(),
            variables: blueprint
                .variables
                .iter()
                .map(|variable| variable.name.clone())
                .collect(),
            methods: blueprint
                .graphs
                .iter()
                .filter(|graph| !EVENTS.contains(&graph.name.as_str()))
                .map(|graph| Call {
                    target: CallTarget::OwnObject,
                    method: graph.name.clone(),
                    arguments: graph
                        .parameters
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .collect(),
                    returns_value: graph.returns.is_some(),
                    pure: false,
                })
                .collect(),
        }
    }
}

/// The kinds of constant a literal node can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LiteralKind {
    Bool,
    Int,
    Float,
    String,
    Vec2,
    Vec3,
}

impl LiteralKind {
    pub(super) const ALL: [Self; 6] = [
        Self::Bool,
        Self::Int,
        Self::Float,
        Self::String,
        Self::Vec2,
        Self::Vec3,
    ];

    pub(super) const fn of(literal: &Literal) -> Self {
        match literal {
            Literal::Bool(_) => Self::Bool,
            Literal::Int(_) => Self::Int,
            Literal::Float(_) => Self::Float,
            Literal::String(_) => Self::String,
            Literal::Vec2(_) => Self::Vec2,
            Literal::Vec3(_) => Self::Vec3,
        }
    }

    /// Its name in the editor.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Bool => texts::current().bool_kind,
            Self::Int => texts::current().int_kind,
            Self::Float => texts::current().float_kind,
            Self::String => texts::current().string_kind,
            // Class names, the same in every language.
            Self::Vec2 => VEC2_CLASS,
            Self::Vec3 => VEC3_CLASS,
        }
    }

    /// The value a new constant of this kind starts with.
    pub(super) const fn default_value(self) -> Literal {
        match self {
            Self::Bool => Literal::Bool(false),
            Self::Int => Literal::Int(0),
            Self::Float => Literal::Float(0.0),
            Self::String => Literal::String(String::new()),
            Self::Vec2 => Literal::Vec2([0.0; 2]),
            Self::Vec3 => Literal::Vec3([0.0; 3]),
        }
    }
}

#[cfg(test)]
mod tests {
    use star_blueprint::{Graph, InspectorOptions, Parameter, Variable};

    use super::*;

    #[test]
    fn methods_are_called_with_the_parameters_of_their_graph() {
        let blueprint = Blueprint {
            class: "Ship".to_owned(),
            extends: None,
            base_arguments: Vec::new(),
            variables: vec![Variable {
                name: "speed".to_owned(),
                ty: None,
                default: Some(Literal::Float(1.0)),
                private: false,
                export: false,
                inspector: InspectorOptions::default(),
            }],
            graphs: vec![Graph {
                name: "boost".to_owned(),
                parameters: vec![Parameter {
                    name: "amount".to_owned(),
                    ty: "float".to_owned(),
                }],
                returns: Some("bool".to_owned()),
                is_override: false,
                private: false,
                nodes: Vec::new(),
                links: Vec::new(),
            }],
        };

        let names = BlueprintNames::of(&blueprint);

        assert_eq!(names.variables, ["speed"]);
        assert_eq!(names.methods[0].method, "boost");
        assert_eq!(names.methods[0].arguments, ["amount"]);
        assert!(names.methods[0].returns_value);
        assert!(!names.methods[0].pure);
    }

    // Regression: a `start` graph that called `start` from this menu
    // never ended.
    #[test]
    fn the_events_the_engine_calls_are_not_offered_as_calls() {
        let graph = |name: &str| Graph {
            name: name.to_owned(),
            parameters: Vec::new(),
            returns: None,
            is_override: true,
            private: false,
            nodes: Vec::new(),
            links: Vec::new(),
        };
        let blueprint = Blueprint {
            class: "Star".to_owned(),
            extends: Some("Node".to_owned()),
            base_arguments: Vec::new(),
            variables: Vec::new(),
            graphs: vec![graph("start"), graph("update"), graph("spin")],
        };

        let names = BlueprintNames::of(&blueprint);

        let methods: Vec<&str> = names
            .methods
            .iter()
            .map(|call| call.method.as_str())
            .collect();
        assert_eq!(methods, ["spin"]);
    }

    #[test]
    fn every_kind_of_literal_starts_with_a_value_of_its_kind() {
        for kind in LiteralKind::ALL {
            assert_eq!(LiteralKind::of(&kind.default_value()), kind);
        }
    }
}
