//! Rule `learned`: the signal a `learned` instance names as its `train.target` is of the type
//! of the instance's output port, else `TypeMismatch` at `<path>/<instance>.train.target`,
//! after the connections of the composite, in instance order (rule `check-order`).

use crate::check::{Body, Checked, Member};
use crate::document::Composite;
use crate::refusal::{Refusal, RefusalWord};
use crate::types::Type;

pub(super) fn types(
    composite: &Composite,
    members: &[Member],
    entries: &[Result<Checked, Refusal>],
    path: &str,
) -> Result<(), Refusal> {
    for member in members {
        let Body::Atom(unit) = &member.body else {
            continue;
        };
        let Some(node) = unit.learned() else {
            continue;
        };
        let target = node.training.target.as_str();
        let Some(ty) = signal_type(composite, members, entries, target) else {
            continue;
        };
        if *ty != node.output.ty {
            return Err(Refusal::new(
                RefusalWord::TypeMismatch,
                format!("{path}/{}.train.target", member.name),
                format!(
                    "the target `{target}` is of {ty}; the output `{}` is of {}, and the two are \
                     equal",
                    node.output.name, node.output.ty
                ),
            ));
        }
    }
    Ok(())
}

/// The type of the signal `target` of `composite`: an exposed input, or an output of an
/// instance at a path below it. `None` when there is no such signal, which the reader refuses.
fn signal_type<'a>(
    composite: &'a Composite,
    members: &'a [Member],
    entries: &'a [Result<Checked, Refusal>],
    target: &str,
) -> Option<&'a Type> {
    let Some((path, port)) = target.rsplit_once('.') else {
        return composite
            .inputs
            .iter()
            .find(|input| input.name == *target)
            .map(|input| &input.ty);
    };
    let mut members = members;
    let mut segments = path.split('/').peekable();
    while let Some(segment) = segments.next() {
        let member = members.iter().find(|member| member.name == *segment)?;
        if segments.peek().is_none() {
            return member
                .outputs
                .iter()
                .find(|output| output.name == *port)
                .map(|output| &output.ty);
        }
        let Body::Composite(index) = member.body else {
            return None;
        };
        members = match entries.get(index)? {
            Ok(checked) => &checked.members,
            Err(_) => return None,
        };
    }
    None
}
