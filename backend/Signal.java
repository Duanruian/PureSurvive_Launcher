import com.sun.net.httpserver.*;
import javax.net.ssl.*;
import java.net.InetSocketAddress;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import static java.nio.charset.StandardCharsets.US_ASCII;

/** One offer, one answer. No game traffic or persistent room records. */
public class Signal {
    static final SecureRandom rng = new SecureRandom();
    static final Map<String, Room> rooms = new HashMap<>();
    static final Map<String, Integer> requests = new HashMap<>();
    static long minute;
    static String token(int bytes) {
        byte[] b = new byte[bytes];
        rng.nextBytes(b);
        return HexFormat.of().formatHex(b);
    }
    static class Room {
        final long until = System.nanoTime() + TimeUnit.MINUTES.toNanos(5);
        final String owner = token(24);
        final String ip;
        final byte[] offer;
        byte[] answer;
        Room(String ip, byte[] offer) { this.ip = ip; this.offer = offer; }
    }
    static synchronized boolean allowed(String ip) {
        long now = System.currentTimeMillis()/60000;
        if (minute != now) { minute = now; requests.clear(); }
        return requests.size() < 5000 && requests.merge(ip, 1, Integer::sum) <= 180;
    }
    static synchronized byte[] exchange(String ip, String path, String key, byte[] data) {
        if (path.equals("/create") && data.length > 0) {
            if (rooms.size() >= 500 || rooms.values().stream().filter(r -> r.ip.equals(ip)).count() >= 15) return null;
            Room r = new Room(ip, data);
            String id = token(8);
            rooms.put(id,r);
            return (id+":"+r.owner).getBytes(US_ASCII);
        }
        if (!path.matches("/(offer|answer|poll|cancel)/[0-9a-f]{16}")) return null;
        String id = path.substring(path.lastIndexOf('/')+1);
        Room r = rooms.get(id);
        if (r == null || r.until <= System.nanoTime()) return null;
        if (path.startsWith("/offer/") && r.answer == null) return r.offer;
        if (path.startsWith("/answer/") && r.answer == null && data.length > 0) {
            r.answer = data;
            return new byte[0];
        }
        if (!r.owner.equals(key)) return null;
        if (path.startsWith("/cancel/")) rooms.remove(id);
        else if (path.startsWith("/poll/")) return r.answer == null ? new byte[0] : r.answer;
        else return null;
        return new byte[0];
    }
    static void handle(HttpExchange x) throws java.io.IOException {
        try (x) {
            String ip = x.getRemoteAddress().getAddress().getHostAddress();
            String path = x.getRequestURI().getPath();
            if (!allowed(ip)) { x.sendResponseHeaders(429,-1); return; }
            byte[] out;
            if (path.equals("/health")) out = "ok".getBytes(US_ASCII);
            else {
                if (!x.getRequestMethod().equals("POST")) { x.sendResponseHeaders(405,-1); return; }
                byte[] data = x.getRequestBody().readNBytes(32769);
                if (data.length > 32768) { x.sendResponseHeaders(413,-1); return; }
                out = exchange(ip,path,x.getRequestHeaders().getFirst("X-Owner"),data);
            }
            if (out == null) { x.sendResponseHeaders(404,-1); return; }
            x.getResponseHeaders().set("Cache-Control","no-store");
            x.sendResponseHeaders(200,out.length);
            x.getResponseBody().write(out);
        }
    }
    public static void main(String[] args) throws Exception {
        char[] password = Files.readString(Path.of("store.pass")).strip().toCharArray();
        var store = KeyStore.getInstance(Path.of("signal.p12").toFile(),password);
        var km = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        km.init(store,password);
        var tls = SSLContext.getInstance("TLS");
        tls.init(km.getKeyManagers(),null,null);
        var server = HttpsServer.create(new InetSocketAddress(11451),64);
        server.setHttpsConfigurator(new HttpsConfigurator(tls));
        server.setExecutor(Executors.newVirtualThreadPerTaskExecutor());
        server.createContext("/",Signal::handle);
        Executors.newSingleThreadScheduledExecutor().scheduleAtFixedRate(() -> {
            synchronized (Signal.class) { rooms.values().removeIf(r -> r.until <= System.nanoTime()); }
        },10,10,TimeUnit.SECONDS);
        server.start();
    }
}
