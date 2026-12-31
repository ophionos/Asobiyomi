package okhttp3; public class OkHttpClient {
    public native Builder newBuilder();
    public native Call newCall(Request request);
    public static class Builder {
        public native Builder addInterceptor(Interceptor interceptor);
        public native OkHttpClient build();
    }
}
