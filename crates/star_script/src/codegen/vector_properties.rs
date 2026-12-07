//! The fields of engine classes that are vectors of other `float` fields
//! of the object (`position` of `Node`, decision 93): read as a new vector
//! with their values, assigned by copying the vector's components into
//! them.

use super::names::ident;
use super::statements::Body;
use super::writer::Writer;
use super::{Result, internal};
use crate::Span;
use crate::ast::{AssignOperator, Expr};
use crate::semantic::{ClassId, MemberRef, Type, vector_property};

/// A vector property of an engine class, as the code reaches it.
pub(super) struct VectorProperty {
    /// `Vec2` or `Vec3`: the type of the property.
    vector: Type,
    /// The `float` fields it is made of, in order: the class that declares
    /// each one, and its Rust name.
    components: Vec<(ClassId, String)>,
}

/// How the code reaches the fields that a class declares, of one object.
type Holder<'a> = &'a dyn Fn(ClassId) -> String;

impl Body<'_> {
    /// The field `index` of `class` as a vector property, if it is one.
    pub(super) fn vector_property(&self, class: ClassId, index: usize) -> Option<VectorProperty> {
        let classes = self.context.analysis.classes();
        let info = classes.class(class);
        let field = info.fields.get(index)?;
        let names = vector_property(&info.name, &field.name)?;
        let components = names
            .iter()
            .map(|name| {
                let found = classes.find_member(class, name)?;
                matches!(found.member, MemberRef::Field(_)).then(|| (found.class, ident(name)))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(VectorProperty {
            vector: field.ty.clone(),
            components,
        })
    }

    /// The new vector `property` gives, of the object whose fields
    /// `holder` reaches.
    pub(super) fn read_vector_property(
        &self,
        property: &VectorProperty,
        holder: Holder<'_>,
        span: Span,
    ) -> Result<String> {
        let Type::Class(vector) = property.vector else {
            return Err(internal("vector property without a vector", span));
        };
        let components: Vec<String> = property
            .components
            .iter()
            .map(|(class, name)| format!("{}.{name}.get()", holder(*class)))
            .collect();
        Ok(format!(
            "{}::new({})",
            self.context.class_path(vector),
            components.join(", ")
        ))
    }

    /// `object.property operator value` (on `self` without `object`): the
    /// new vector's components copied into the object's fields.
    pub(super) fn assign_vector_property(
        &self,
        out: &mut Writer,
        property: &VectorProperty,
        object: Option<&Expr>,
        (operator, value): (AssignOperator, &Expr),
        span: Span,
    ) -> Result<()> {
        let Type::Class(vector) = property.vector else {
            return Err(internal("vector property without a vector", span));
        };
        out.open("{");
        let of_object = |class: ClassId| self.fields_of(class, "owner_");
        let of_self = |class: ClassId| self.own_fields(class);
        let holder: Holder<'_> = match object {
            Some(object) => {
                out.line(&format!("let owner_ = {};", self.expression(object)?));
                &of_object
            }
            None => &of_self,
        };
        let current = self.read_vector_property(property, holder, span)?;
        let new_value = self.new_value(operator, &property.vector, &current, value)?;
        out.line(&format!("let vector_ = {new_value};"));
        out.line(&format!(
            "let components_ = {}::HasFields::fields(&*vector_).components();",
            self.context.class_path(vector)
        ));
        for (position, (class, name)) in property.components.iter().enumerate() {
            out.line(&format!(
                "{}.{name}.set(components_[{position}]);",
                holder(*class)
            ));
        }
        out.close("}");
        Ok(())
    }
}
