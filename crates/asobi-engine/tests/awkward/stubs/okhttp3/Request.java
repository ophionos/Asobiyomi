package okhttp3; public class Request {
    public native String header(String name);
    public native Builder newBuilder();
    public static class Builder {
        public native Builder url(String url);
        public native Builder header(String name, String value);
        public native Request build();
    }
}
