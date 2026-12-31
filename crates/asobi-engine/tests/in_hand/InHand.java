import java.util.*;
import kotlin.collections.CollectionsKt;
import kotlin.jvm.functions.Function1;
import kotlin.sequences.SequencesKt;
import rx.Observable;
import rx.functions.Func1;

/** Native code of dexvm calls back into this again and again, and holds the results until it is done. Each method returns how many are wrong. */
public class InHand {
    static class Item {
        final String title;
        Item(String title) { this.title = title; }
    }

    static class Make implements Function1, Func1 {
        public Object invoke(Object x) { return new Item(title(x)); }
        public Object call(Object x) { return invoke(x); }
    }

    static class Several implements Func1 {
        public Object call(Object x) { return Observable.from(new ArrayList(Collections.singletonList(new Item(title(x))))); }
    }

    /** Leaves garbage, whose place the next object takes. */
    static String title(Object x) {
        for (int i = 0; i < 20; i++) new Item("garbage " + i);
        return "title " + x;
    }

    static List<String> numbers(int n) {
        List<String> list = new ArrayList<>();
        for (int i = 0; i < n; i++) list.add("" + i);
        return list;
    }

    static int wrong(int n, List made) {
        int wrong = made.size() == n ? 0 : 1000;
        for (int i = 0; i < made.size(); i++) {
            Object item = made.get(i);
            if (!(item instanceof Item) || !("title " + i).equals(((Item) item).title)) wrong++;
        }
        return wrong;
    }

    public static int sequence(int n) {
        return wrong(n, SequencesKt.toList(SequencesKt.map(CollectionsKt.asSequence(numbers(n)), new Make())));
    }

    public static int observable(int n) {
        return wrong(n, (List) Observable.from(numbers(n)).map(new Make()).toList().toBlocking().first());
    }

    public static int observables(int n) {
        return wrong(n, (List) Observable.from(numbers(n)).flatMap(new Several()).toList().toBlocking().first());
    }
}
