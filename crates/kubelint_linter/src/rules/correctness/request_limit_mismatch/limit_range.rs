//! The comparisons inside a `LimitRange` item (`ValidateLimitRange`).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use kubelint_source::TextRange;
use kubelint_yaml::Node;

use super::{last_entries, nanos, overcommit_allowed, text};
use crate::ObjectContext;

/// A value of an item, with the field that holds it once the server fills in defaults and
/// the field where it is written.
#[derive(Clone, Copy)]
struct Value<'a> {
    field: &'static str,
    written: &'static str,
    node: &'a Node,
    /// In nanos, rounded up to a thousandth as the server rounds a resource list.
    nanos: i128,
}

impl Value<'_> {
    fn describe(self) -> String {
        let value = format!("`{}` `{}`", self.field, text(self.node));
        if self.field == self.written {
            value
        } else {
            format!("{value} (from `{}`)", self.written)
        }
    }
}

type List<'a> = BTreeMap<&'a str, Value<'a>>;

pub(super) fn check(cx: &mut ObjectContext<'_>) {
    let items = cx.object().node().get_path(&["spec", "limits"]);
    let mut reported = HashSet::new();
    for item in items.into_iter().flat_map(Node::items) {
        check_item(cx, item, &mut reported);
    }
}

fn check_item(cx: &mut ObjectContext<'_>, item: &Node, reported: &mut HashSet<[TextRange; 2]>) {
    let kind = item.get("type").and_then(Node::as_str);
    let min = list(item, "min");
    let max = list(item, "max");
    let ratio = list(item, "maxLimitRequestRatio");
    let (mut default, mut default_request) = match kind {
        // The server forbids both fields in a `Pod` item, a check of its own.
        Some("Pod") => (List::new(), List::new()),
        _ => (list(item, "default"), list(item, "defaultRequest")),
    };
    if kind == Some("Container") {
        fill(&mut default, &max, "default");
        fill(&mut default_request, &default, "defaultRequest");
        fill(&mut default_request, &min, "defaultRequest");
    }
    let resources: BTreeSet<&str> = [&min, &max, &default, &default_request, &ratio]
        .into_iter()
        .flat_map(|list| list.keys().copied())
        .collect();
    for resource in resources {
        let (min, max) = (min.get(resource), max.get(resource));
        let (default, request) = (default.get(resource), default_request.get(resource));
        // (bound, value, where the server reports a value above its bound)
        let pairs = [
            (max, min, min),
            (request, min, request),
            (max, request, request),
            (default, request, request),
            (default, min, default),
            (max, default, default),
        ];
        // Written pairs first, so a filled-in copy is not the one reported.
        let ordered = pairs
            .iter()
            .filter(|(bound, value, _)| written(*bound) && written(*value))
            .chain(&pairs);
        for &(bound, value, at) in ordered {
            let (Some(&bound), Some(&value), Some(&at)) = (bound, value, at) else {
                continue;
            };
            if value.nanos > bound.nanos && first_time(reported, bound, value) {
                let message = format!(
                    "`{resource}` {} of the LimitRange is above {}",
                    value.describe(),
                    bound.describe()
                );
                report(cx, at, message, HELP_ORDER);
            }
        }
        if let (Some(&ratio), Some(&min), Some(&max)) = (ratio.get(resource), min, max)
            && ratio_above_spread(ratio.nanos, min.nanos, max.nanos)
        {
            let message = format!(
                "`{resource}` {} of the LimitRange is above {} divided by {}",
                ratio.describe(),
                max.describe(),
                min.describe()
            );
            report(cx, ratio, message, HELP_RATIO);
        }
        if let (Some(&default), Some(&request)) = (default, request)
            && !overcommit_allowed(resource)
            && default.nanos != request.nanos
            && first_time(reported, default, request)
        {
            let message = format!(
                "`{resource}` {} of the LimitRange differs from {}, and this resource cannot be \
                 overcommitted",
                request.describe(),
                default.describe()
            );
            report(cx, request, message, HELP_EXACT);
        }
    }
}

fn written(value: Option<&Value<'_>>) -> bool {
    value.is_some_and(|value| value.field == value.written)
}

fn report(cx: &mut ObjectContext<'_>, at: Value<'_>, message: String, help: &str) {
    cx.report(cx.diagnostic(at.node.range, message).with_help(help));
}

/// Whether two values written in other places are compared for the first time. A value
/// the server fills in from another compares like that one, so it is reported once.
fn first_time(reported: &mut HashSet<[TextRange; 2]>, a: Value<'_>, b: Value<'_>) -> bool {
    let mut pair = [a.node.range, b.node.range];
    pair.sort_by_key(|range| (range.start(), range.end()));
    pair[0] != pair[1] && reported.insert(pair)
}

/// Whether `maxLimitRequestRatio` is above `max / min`, computed as the server does when
/// every value is below `resource.MaxMilliValue` (`i64::MAX / 1000` whole units in
/// apimachinery): in thousandths, rounded up, divided as 64-bit floats. Above it, the
/// server divides whole values that saturate at `i64::MAX`, and its answer differs by
/// version, so the ratio is not compared.
#[expect(
    clippy::cast_precision_loss,
    reason = "the server divides 64-bit floats"
)]
fn ratio_above_spread(ratio: i128, min: i128, max: i128) -> bool {
    const MAX_MILLI_VALUE: i128 = i64::MAX as i128 / 1000;
    if [ratio, min, max]
        .into_iter()
        .any(|nanos| ceil_div(nanos, 1_000_000_000) >= MAX_MILLI_VALUE)
    {
        return false;
    }
    let millis = |nanos: i128| ceil_div(nanos, 1_000_000);
    millis(ratio) as f64 / 1000.0 > millis(max) as f64 / millis(min) as f64
}

fn ceil_div(a: i128, b: i128) -> i128 {
    (a + b - 1).div_euclid(b)
}

fn fill<'a>(target: &mut List<'a>, from: &List<'a>, field: &'static str) {
    for (&resource, &value) in from {
        target.entry(resource).or_insert(Value { field, ..value });
    }
}

/// The values of a resource list that parse, are not negative and fit in 128 bits of
/// nanos (about `1.7e29`).
fn list<'a>(item: &'a Node, field: &'static str) -> List<'a> {
    item.get(field)
        .into_iter()
        .flat_map(last_entries)
        .filter_map(|(resource, entry)| {
            let value = Value {
                field,
                written: field,
                node: &entry.value,
                nanos: ceil_div(nanos(&entry.value)?, 1_000_000).checked_mul(1_000_000)?,
            };
            Some((resource, value))
        })
        .collect()
}

const HELP_ORDER: &str = "keep `min` at or below `defaultRequest`, `defaultRequest` at or below `default`, and `default` at or below `max`";

const HELP_RATIO: &str =
    "lower the ratio to `max` divided by `min` or below, or widen the range between them";

const HELP_EXACT: &str =
    "set `defaultRequest` equal to `default`, or remove it: it defaults to `default`";
