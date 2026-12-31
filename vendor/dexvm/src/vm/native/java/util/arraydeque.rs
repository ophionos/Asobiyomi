//! The lists that are also queues: java.util.ArrayDeque and LinkedList, and kotlin.collections.ArrayDeque. Their class is
//! a subclass of ArrayList here, so all that a list can do comes from there.

use super::arraylist::{list_init, list_iterator, list_remove_at, list_size};
use crate::vm::native::*;

fn items(vm: &mut Vm, queue: JValue) -> Result<&mut Vec<JValue>, NatErr> {
    if !matches!(payload(vm, queue), Some(Native::List(_))) {
        return Err(npe(vm));
    }
    match payload_mut(vm, queue) {
        Some(Native::List(items)) => Ok(items),
        _ => unreachable!(),
    }
}

fn add_first(vm: &mut Vm, args: &[JValue]) -> R {
    items(vm, args[0])?.insert(0, args[1]);
    Ok(JValue::Int(1))
}

fn add_last(vm: &mut Vm, args: &[JValue]) -> R {
    items(vm, args[0])?.push(args[1]);
    Ok(JValue::Int(1))
}

fn first_or_null(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(items(vm, args[0])?.first().copied().unwrap_or(JValue::Null))
}

fn last_or_null(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(items(vm, args[0])?.last().copied().unwrap_or(JValue::Null))
}

fn first(vm: &mut Vm, args: &[JValue]) -> R {
    let item = items(vm, args[0])?.first().copied();
    item.ok_or_else(|| no_such_elem(vm))
}

fn last(vm: &mut Vm, args: &[JValue]) -> R {
    let item = items(vm, args[0])?.last().copied();
    item.ok_or_else(|| no_such_elem(vm))
}

fn take_first(vm: &mut Vm, queue: JValue) -> Result<Option<JValue>, NatErr> {
    let items = items(vm, queue)?;
    Ok((!items.is_empty()).then(|| items.remove(0)))
}

fn poll_first(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(take_first(vm, args[0])?.unwrap_or(JValue::Null))
}

fn poll_last(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(items(vm, args[0])?.pop().unwrap_or(JValue::Null))
}

fn remove_first(vm: &mut Vm, args: &[JValue]) -> R {
    take_first(vm, args[0])?.ok_or_else(|| no_such_elem(vm))
}

fn remove_last(vm: &mut Vm, args: &[JValue]) -> R {
    let item = items(vm, args[0])?.pop();
    item.ok_or_else(|| no_such_elem(vm))
}

fn descending_iterator(vm: &mut Vm, args: &[JValue]) -> R {
    let turned = items(vm, args[0])?.iter().rev().copied().collect();
    let list = alloc(vm, "Ljava/util/ArrayList;", Native::List(turned))?;
    list_iterator(vm, &[list])
}

macro_rules! queue {
    ($table:ident, $class:literal $(, ($name:literal, $sig:literal, $fn:ident))* $(,)?) => {
        pub(crate) const $table: &[NativeEntry] = &[
            ne!($class, "<init>", "()V", true, list_init),
            ne!($class, "<init>", "(I)V", true, list_init),
            ne!($class, "<init>", "(Ljava/util/Collection;)V", true, list_init),
            ne!($class, "addFirst", "(Ljava/lang/Object;)V", true, add_first),
            ne!($class, "addLast", "(Ljava/lang/Object;)V", true, add_last),
            ne!($class, "removeFirst", "()Ljava/lang/Object;", true, remove_first),
            ne!($class, "removeLast", "()Ljava/lang/Object;", true, remove_last),
            $(ne!($class, $name, $sig, true, $fn),)*
        ];
    };
}

macro_rules! java_queue {
    ($table:ident, $class:literal) => {
        queue!(
            $table,
            $class,
            ("push", "(Ljava/lang/Object;)V", add_first),
            ("offer", "(Ljava/lang/Object;)Z", add_last),
            ("offerFirst", "(Ljava/lang/Object;)Z", add_first),
            ("offerLast", "(Ljava/lang/Object;)Z", add_last),
            ("pop", "()Ljava/lang/Object;", remove_first),
            ("remove", "()Ljava/lang/Object;", remove_first),
            ("poll", "()Ljava/lang/Object;", poll_first),
            ("pollFirst", "()Ljava/lang/Object;", poll_first),
            ("pollLast", "()Ljava/lang/Object;", poll_last),
            ("element", "()Ljava/lang/Object;", first),
            ("getFirst", "()Ljava/lang/Object;", first),
            ("getLast", "()Ljava/lang/Object;", last),
            ("peek", "()Ljava/lang/Object;", first_or_null),
            ("peekFirst", "()Ljava/lang/Object;", first_or_null),
            ("peekLast", "()Ljava/lang/Object;", last_or_null),
            ("descendingIterator", "()Ljava/util/Iterator;", descending_iterator),
        );
    };
}

java_queue!(TABLE, "Ljava/util/ArrayDeque;");
java_queue!(LINKED_LIST_TABLE, "Ljava/util/LinkedList;");
queue!(
    KOTLIN_TABLE,
    "Lkotlin/collections/ArrayDeque;",
    ("first", "()Ljava/lang/Object;", first),
    ("last", "()Ljava/lang/Object;", last),
    ("firstOrNull", "()Ljava/lang/Object;", first_or_null),
    ("lastOrNull", "()Ljava/lang/Object;", last_or_null),
    ("removeFirstOrNull", "()Ljava/lang/Object;", poll_first),
    ("removeLastOrNull", "()Ljava/lang/Object;", poll_last),
    ("removeAt", "(I)Ljava/lang/Object;", list_remove_at),
    ("getSize", "()I", list_size),
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queue_is_also_a_list() {
        let mut vm = Vm::new(Vec::new(), Box::new(Vec::new())).unwrap();
        let vm = &mut vm;
        let object = "(Ljava/lang/Object;)";
        for class in ["Ljava/util/ArrayDeque;", "Ljava/util/LinkedList;", "Lkotlin/collections/ArrayDeque;"] {
            let id = vm.ensure_class_by_desc(class).unwrap();
            let queue = JValue::Obj(vm.alloc_instance(id).unwrap());
            let words = ["b", "c", "a"].map(|word| new_str(vm, word));
            let mut call = |on: JValue, name: &str, sig: &str, extra: &[JValue]| {
                inv_virt(vm, on, name, sig, extra).unwrap_or_else(|_| panic!("{class} {name}"))
            };
            call(queue, "<init>", "()V", &[]);
            call(queue, "add", &format!("{object}Z"), &[words[0]]);
            call(queue, "addLast", &format!("{object}V"), &[words[1]]);
            call(queue, "addFirst", &format!("{object}V"), &[words[2]]);
            assert_eq!(call(queue, "get", "(I)Ljava/lang/Object;", &[JValue::Int(1)]), words[0]);
            assert_eq!(call(queue, "contains", &format!("{object}Z"), &[words[1]]), JValue::Int(1));
            let walk = call(queue, "iterator", "()Ljava/util/Iterator;", &[]);
            let mut seen = Vec::new();
            while call(walk, "hasNext", "()Z", &[]) == JValue::Int(1) {
                seen.push(call(walk, "next", "()Ljava/lang/Object;", &[]));
            }
            assert_eq!(seen, [words[2], words[0], words[1]]);
            assert_eq!(call(queue, "removeFirst", "()Ljava/lang/Object;", &[]), words[2]);
            assert_eq!(call(queue, "removeLast", "()Ljava/lang/Object;", &[]), words[1]);
            assert_eq!(call(queue, "size", "()I", &[]), JValue::Int(1));
        }
    }
}
