//! Reading a format of the extension's own: the rest of `AbstractDecoder`, and the built-in serializers for maps, pairs and enums when
//! their decoder is not the host's JSON one.

use super::*;

const DESCRIPTOR: &str = "Lkotlinx/serialization/descriptors/SerialDescriptor;";
const ABSTRACT: &str = "Lkotlinx/serialization/encoding/AbstractDecoder;";
const VALUE: &str = "(Lkotlinx/serialization/DeserializationStrategy;)Ljava/lang/Object;";

fn itself(_vm: &mut Vm, args: &[JValue]) -> R {
    Ok(args[0])
}

fn no_value(vm: &mut Vm, args: &[JValue]) -> R {
    let class = obj_class(vm, args[0].as_obj());
    let class = vm.class_desc_str(class);
    Err(serialization_err(vm, format!("'{class}' can't read such a value")))
}

/// `decodeInt()` and its like are `decodeValue()`.
fn value(vm: &mut Vm, args: &[JValue]) -> R {
    inv_virt(vm, args[0], "decodeValue", "()Ljava/lang/Object;", &[])
}

fn whole(vm: &mut Vm, args: &[JValue]) -> R {
    let value = value(vm, args)?;
    Ok(JValue::Int(int_of(vm, value)))
}

fn boolean(vm: &mut Vm, args: &[JValue]) -> R {
    let value = value(vm, args)?;
    Ok(JValue::Int(i32::from(bool_of(vm, value))))
}

fn long(vm: &mut Vm, args: &[JValue]) -> R {
    let value = value(vm, args)?;
    Ok(JValue::Long(long_of(vm, value)))
}

fn float(vm: &mut Vm, args: &[JValue]) -> R {
    let value = value(vm, args)?;
    Ok(JValue::Float(float_of(vm, value)))
}

fn double(vm: &mut Vm, args: &[JValue]) -> R {
    let value = value(vm, args)?;
    Ok(JValue::Double(double_of(vm, value)))
}

fn character_element(vm: &mut Vm, args: &[JValue]) -> R {
    inv_virt(vm, args[0], "decodeChar", "()C", &[])
}

fn inline_element(vm: &mut Vm, args: &[JValue]) -> R {
    let element = inv_virt(vm, args[1], "getElementDescriptor", &format!("(I){DESCRIPTOR}"), &[args[2]])?;
    let sig = format!("({DESCRIPTOR})Lkotlinx/serialization/encoding/Decoder;");
    inv_virt(vm, args[0], "decodeInline", &sig, &[element])
}

fn nullable_value(vm: &mut Vm, args: &[JValue]) -> R {
    let there = inv_virt(vm, args[0], "decodeNotNullMark", "()Z", &[])?;
    if bool_of(vm, there) {
        inv_virt(vm, args[0], "decodeSerializableValue", VALUE, &[args[1]])
    } else {
        inv_virt(vm, args[0], "decodeNull", "()Ljava/lang/Void;", &[])
    }
}

/// The parts of a value, in their order. `serializers` belong to one element after the other, over and over for a map.
pub(super) fn parts(vm: &mut Vm, serializer: JValue, decoder: JValue, serializers: &[JValue]) -> Result<Vec<(usize, JValue)>, NatErr> {
    let descriptor = serializer_get_descriptor(vm, serializer)?;
    let sig = format!("({DESCRIPTOR})Lkotlinx/serialization/encoding/CompositeDecoder;");
    let composite = inv_virt(vm, decoder, "beginStructure", &sig, &[descriptor])?;
    let mut parts = Vec::new();
    loop {
        let index = inv_virt(vm, composite, "decodeElementIndex", &format!("({DESCRIPTOR})I"), &[descriptor])?;
        let index = int_of(vm, index);
        if index < 0 {
            break;
        }
        let serializer = serializers[index as usize % serializers.len()];
        let sig = format!("({DESCRIPTOR}ILkotlinx/serialization/DeserializationStrategy;Ljava/lang/Object;)Ljava/lang/Object;");
        let args = [descriptor, JValue::Int(index), serializer, JValue::Null];
        parts.push((index as usize, inv_virt(vm, composite, "decodeSerializableElement", &sig, &args)?));
    }
    inv_virt(vm, composite, "endStructure", &format!("({DESCRIPTOR})V"), &[descriptor])?;
    Ok(parts)
}

pub(super) fn map(vm: &mut Vm, serializer: JValue, decoder: JValue, key: JValue, value: JValue) -> R {
    let parts = parts(vm, serializer, decoder, &[key, value])?;
    let map = alloc(vm, "Ljava/util/LinkedHashMap;", Native::Map(Vec::new()))?;
    for entry in parts.chunks(2) {
        let [(_, key), (_, value)] = *entry else {
            return Err(serialization_err(vm, "a map ended with a key"));
        };
        inv_virt(vm, map, "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", &[key, value])?;
    }
    Ok(map)
}

pub(super) fn enumeration(vm: &mut Vm, serializer: JValue, decoder: JValue, values: &[JValue]) -> R {
    let descriptor = serializer_get_descriptor(vm, serializer)?;
    let index = inv_virt(vm, decoder, "decodeEnum", &format!("({DESCRIPTOR})I"), &[descriptor])?;
    let index = int_of(vm, index);
    match usize::try_from(index).ok().and_then(|index| values.get(index)) {
        Some(value) => Ok(*value),
        None => Err(serialization_err(vm, format!("{index} is not among the {} values of this enum", values.len()))),
    }
}

pub(crate) const TABLE: &[NativeEntry] = &[
    ne!(ABSTRACT, "decodeValue", "()Ljava/lang/Object;", true, no_value),
    ne!(ABSTRACT, "decodeBoolean", "()Z", true, boolean),
    ne!(ABSTRACT, "decodeByte", "()B", true, whole),
    ne!(ABSTRACT, "decodeShort", "()S", true, whole),
    ne!(ABSTRACT, "decodeInt", "()I", true, whole),
    ne!(ABSTRACT, "decodeChar", "()C", true, whole),
    ne!(ABSTRACT, "decodeLong", "()J", true, long),
    ne!(ABSTRACT, "decodeFloat", "()F", true, float),
    ne!(ABSTRACT, "decodeDouble", "()D", true, double),
    ne!(ABSTRACT, "decodeString", "()Ljava/lang/String;", true, value),
    ne!(ABSTRACT, "decodeEnum", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)I", true, whole),
    ne!(ABSTRACT, "decodeCharElement", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)C", true, character_element),
    ne!(ABSTRACT, "decodeInline", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)Lkotlinx/serialization/encoding/Decoder;", true, itself),
    ne!(ABSTRACT, "decodeInlineElement", "(Lkotlinx/serialization/descriptors/SerialDescriptor;I)Lkotlinx/serialization/encoding/Decoder;", true, inline_element),
    ne!(ABSTRACT, "decodeNullableSerializableValue", VALUE, true, nullable_value),
];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    thread_local!(static INPUT: std::cell::RefCell<Vec<JValue>> = const { std::cell::RefCell::new(Vec::new()) });

    // What an extension's format would override: the next value, and the index of the next element, both from one list.
    fn next(_vm: &mut Vm, _args: &[JValue]) -> R {
        Ok(INPUT.with_borrow_mut(|input| input.remove(0)))
    }

    const FORMAT: &str = "Lkotlinx/serialization/encoding/TestDecoder;";
    pub(crate) const TABLE: &[NativeEntry] = &[
        ne!(FORMAT, "decodeValue", "()Ljava/lang/Object;", true, next),
        ne!(FORMAT, "decodeElementIndex", "(Lkotlinx/serialization/descriptors/SerialDescriptor;)I", true, next),
    ];

    #[test]
    fn an_extension_reads_its_own_format() {
        let mut vm = Vm::new(Vec::new(), Box::new(Vec::new())).unwrap();
        let vm = &mut vm;
        let [string, int, boolean] = [("String", PrimitiveSerializerKind::String), ("Int", PrimitiveSerializerKind::Int), ("Boolean", PrimitiveSerializerKind::Int)]
            .map(|(name, kind)| alloc(vm, &format!("Lkotlinx/serialization/internal/{name}Serializer;"), Native::PrimitiveSerializer(kind)).unwrap());
        let list = alloc(vm, "Lkotlinx/serialization/internal/ArrayListSerializer;", Native::ArrayListSerializer { child: int }).unwrap();
        let map = Native::LinkedHashMapSerializer { key: string, value: list };
        let map = alloc(vm, "Lkotlinx/serialization/internal/LinkedHashMapSerializer;", map).unwrap();
        let pair = alloc(vm, "Lkotlinx/serialization/internal/PairSerializer;", Native::TupleSerializer(vec![string, boolean])).unwrap();
        let [first, second] = ["first", "second"].map(|name| new_str(vm, name));
        let kinds = Native::EnumSerializer { values: vec![first, second], names: vec!["A".into(), "B".into()] };
        let kinds = alloc(vm, "Lkotlinx/serialization/internal/EnumSerializer;", kinds).unwrap();

        let decoder = alloc(vm, FORMAT, Native::Opaque).unwrap();
        let key = new_str(vm, "key");
        let four = alloc(vm, "Ljava/lang/Integer;", Native::IntBox(4)).unwrap();
        let yes = alloc(vm, "Ljava/lang/Boolean;", Native::BoolBox(true)).unwrap();
        let (at, end) = (JValue::Int, JValue::Int(-1));
        for (serializer, input, expected) in [
            (map, vec![at(0), key, at(1), at(0), four, at(1), four, end, end], "{key=[4, 4]}"),
            (pair, vec![at(1), yes, at(0), key, end], "(key, true)"),
            (kinds, vec![at(1)], "second"),
        ] {
            INPUT.set(input);
            let value = inv_virt(vm, decoder, "decodeSerializableValue", VALUE, &[serializer]).unwrap();
            assert_eq!(to_string_of(vm, value).unwrap(), expected);
            assert!(INPUT.take().is_empty());
        }
    }
}
