package keiyoushi.source;

import eu.kanade.tachiyomi.network.interceptor.RateLimitInterceptorKt;
import eu.kanade.tachiyomi.source.model.Page;
import eu.kanade.tachiyomi.source.online.HttpSource;
import java.util.concurrent.Semaphore;
import okhttp3.*;

/** A source whose pages are awkward to load several at a time. The page's address says how. */
public class Generated extends HttpSource {
    private final Semaphore lock = new Semaphore(1);
    private OkHttpClient client;
    private String token;
    private int asked;

    public long getId() { return 7; }
    public String getName() { return "Awkward"; }
    public String getLang() { return "en"; }
    public String getBaseUrl() { return "https://awkward.invalid"; }
    public boolean getSupportsLatest() { return false; }

    public OkHttpClient getClient() {
        if (client == null) {
            // Two limits: the first one counts what the second one holds up.
            OkHttpClient.Builder b = getNetwork().getClient().newBuilder().addInterceptor(new Awkward());
            b = RateLimitInterceptorKt.rateLimit(b, 5, 400);
            client = RateLimitInterceptorKt.rateLimit(b, 2, 400).build();
        }
        return client;
    }

    public Request getImageRequest(Page page) {
        String url = page.getImageUrl();
        // Another address each time.
        if (url.contains("changes")) url += "?" + asked++;
        return new Request.Builder().url(url).header("X-Kind", url.contains("token") ? "token" : "plain").build();
    }

    private class Awkward implements Interceptor {
        public Response intercept(Chain chain) {
            Request request = chain.request();
            if (!lock.tryAcquire()) throw new IllegalStateException("the lock is still held");
            try {
                synchronized (Generated.this) {
                    if (token == null && "token".equals(request.header("X-Kind"))) {
                        // A request before the picture's own. It is asked for once.
                        getNetwork().getClient().newCall(new Request.Builder().url("https://awkward.invalid/get-token").build()).execute().close();
                        token = "t";
                    }
                }
                return chain.proceed(token == null ? request : request.newBuilder().header("X-Token", token).build());
            } catch (IllegalStateException e) {
                throw e;
            } catch (RuntimeException e) {
                // An extension that tries another server when one fails.
                return chain.proceed(request.newBuilder().url("https://awkward.invalid/second").build());
            } finally {
                lock.release();
            }
        }
    }
}
