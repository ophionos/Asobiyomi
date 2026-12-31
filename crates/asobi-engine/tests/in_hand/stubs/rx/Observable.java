package rx; public class Observable {
    public static native Observable from(Iterable x);
    public native Observable map(rx.functions.Func1 f);
    public native Observable flatMap(rx.functions.Func1 f);
    public native Observable toList();
    public native rx.observables.BlockingObservable toBlocking();
}
