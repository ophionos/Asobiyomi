package kotlinx.serialization.encoding;

import kotlinx.serialization.DeserializationStrategy;
import kotlinx.serialization.descriptors.SerialDescriptor;

public interface CompositeDecoder {
    int decodeElementIndex(SerialDescriptor descriptor);
    int decodeIntElement(SerialDescriptor descriptor, int index);
    Object decodeSerializableElement(SerialDescriptor descriptor, int index, DeserializationStrategy serializer, Object previous);
    Object decodeNullableSerializableElement(SerialDescriptor descriptor, int index, DeserializationStrategy serializer, Object previous);
    void endStructure(SerialDescriptor descriptor);
}
