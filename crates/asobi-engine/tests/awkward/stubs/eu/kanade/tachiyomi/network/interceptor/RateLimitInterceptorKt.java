package eu.kanade.tachiyomi.network.interceptor; public class RateLimitInterceptorKt {
    public static native okhttp3.OkHttpClient.Builder rateLimit(okhttp3.OkHttpClient.Builder b, int permits, long period);
}
