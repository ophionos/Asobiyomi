import java.lang.annotation.Annotation;
import java.util.List;
import kotlinx.serialization.KSerializer;
import kotlinx.serialization.builtins.BuiltinSerializersKt;
import kotlinx.serialization.descriptors.SerialDescriptor;
import kotlinx.serialization.encoding.*;
import kotlinx.serialization.internal.*;
import kotlinx.serialization.protobuf.*;

/**
 * What Kotlin generates for these classes, by hand:
 * class Page(@ProtoNumber(1) val version: Int = 0, @ProtoNumber(3) val key: ByteArray, @ProtoNumber(4) val inner: Page?,
 *            @ProtoNumber(5) val more: List<Page>, @ProtoNumber(6) val seed: ByteArray?)
 */
public class Proto implements GeneratedSerializer {
    private static final Proto PAGE = new Proto();
    private final PluginGeneratedSerialDescriptor descriptor = new PluginGeneratedSerialDescriptor("Page", this, 5);

    private Proto() {
        int[] numbers = {1, 3, 4, 5, 6};
        for (int i = 0; i < 5; i++) {
            descriptor.addElement("element" + i, i == 0);
            descriptor.pushAnnotation(new Number(numbers[i]));
        }
    }

    private static class Number implements ProtoNumber {
        private final int number;
        Number(int number) { this.number = number; }
        public int number() { return number; }
        public Class<? extends Annotation> annotationType() { return ProtoNumber.class; }
    }

    public SerialDescriptor getDescriptor() { return descriptor; }

    public KSerializer[] childSerializers() {
        KSerializer bytes = BuiltinSerializersKt.ByteArraySerializer();
        return new KSerializer[] {null, bytes, BuiltinSerializersKt.getNullable(this), new ArrayListSerializer(this), BuiltinSerializersKt.getNullable(bytes)};
    }

    /** A page is told as a line: its version, its key, its inner page, the pages in its list, its seed. "-" was never given. */
    public Object deserialize(Decoder decoder) {
        CompositeDecoder in = decoder.beginStructure(descriptor);
        int version = 0;
        String key = "-", inner = "-", more = "-", seed = "-";
        while (true) {
            int index = in.decodeElementIndex(descriptor);
            if (index == -1) break;
            switch (index) {
                case 0: version = in.decodeIntElement(descriptor, 0); break;
                case 1: key = hex(in.decodeSerializableElement(descriptor, 1, BuiltinSerializersKt.ByteArraySerializer(), null)); break;
                case 2: inner = (String) in.decodeNullableSerializableElement(descriptor, 2, this, null); break;
                case 3: more = list(in.decodeSerializableElement(descriptor, 3, new ArrayListSerializer(this), null)); break;
                default: seed = hex(in.decodeNullableSerializableElement(descriptor, 4, BuiltinSerializersKt.ByteArraySerializer(), null));
            }
        }
        in.endStructure(descriptor);
        return "(" + version + " " + key + " " + inner + " " + more + " " + seed + ")";
    }

    private static String list(Object pages) {
        StringBuilder all = new StringBuilder("[");
        for (Object page : (List<?>) pages) all.append((String) page);
        return all.append("]").toString();
    }

    private static String hex(Object bytes) {
        if (bytes == null) return "null";
        StringBuilder all = new StringBuilder("x");
        for (byte b : (byte[]) bytes) all.append((b & 255) + ".");
        return all.toString();
    }

    private static final byte[][] MESSAGES = {
        // A key whose bytes are no message, and one that is empty.
        {8, 2, 26, 3, 0, -1, 7},
        {26, 0},
        // An inner page with a key, two pages in the list, a seed.
        {26, 1, 1, 34, 5, 8, 9, 26, 1, 2, 42, 3, 26, 1, 3, 42, 3, 26, 1, 4, 50, 1, 5},
    };

    public static String read(int message) {
        return (String) ProtoBuf.decodeFromByteArray$default(null, PAGE, MESSAGES[message], 0, null);
    }
}
