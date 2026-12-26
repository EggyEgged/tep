// libevent + llhttp, one event loop, bounded admission and output queues.
// Like the other controls, serve only the valid, sequential GET workload.
#include <assert.h>
#include <errno.h>
#include <event2/buffer.h>
#include <event2/bufferevent.h>
#include <event2/event.h>
#include <event2/listener.h>
#include <llhttp.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum { MAX_CLIENTS = 1024, MAX_HEADERS = 65540 };
static struct evconnlistener *listener;
static size_t clients;
static int echo;
static llhttp_settings_t settings;
typedef struct { unsigned char *data; size_t len; } Reply;
static Reply replies[3][2];

static void reply(int idx, const char *status, const char *type,
                  const void *body, size_t size) {
    for (int keep = 0; keep <= 1; ++keep) {
        Reply *r = &replies[idx][keep];
        r->data = malloc(256 + size);
        assert(r->data);
        int len = snprintf((char *)r->data, 256,
            "HTTP/1.1 %s\r\nContent-Type: %s\r\nConnection: %s\r\nContent-Length: %zu\r\n\r\n",
            status, type, keep ? "keep-alive" : "close", size);
        assert(len > 0 && len < 256);
        memcpy(r->data + len, body, size);
        r->len = (size_t)len + size;
    }
}

typedef struct {
    llhttp_t parser;
    size_t length, fields;
    int index, host, host_value, has_name, closing;
} Connection;

static int url(llhttp_t *p, const char *bytes, size_t n) {
    Connection *c = p->data;
    c->index = n == 1 && *bytes == '/' ? 0 : n == 6 && !memcmp(bytes,"/asset",6) ? 1 : 2;
    return 0;
}

static int field(llhttp_t *p, const char *bytes, size_t n) {
    Connection *c = p->data;
    c->has_name = n == 4 && !strncasecmp(bytes,"host",4);
    c->host += c->has_name;
    return ++c->fields > 100 || (n == 14 && !strncasecmp(bytes,"content-length",n))
        || (n == 17 && !strncasecmp(bytes,"transfer-encoding",n));
}

static int value(llhttp_t *p, const char *bytes, size_t n) {
    Connection *c = p->data;
    (void)bytes;
    if (c->has_name && n) c->host_value = 1;
    return 0;
}

static void drop(struct bufferevent *bev, short events, void *arg) {
    (void)events;
    bufferevent_free(bev);
    free(arg);
    if (clients-- == MAX_CLIENTS) assert(!evconnlistener_enable(listener));
}

static void written(struct bufferevent *bev, void *arg) {
    Connection *c = arg;
    if (c->closing) drop(bev, 0, c);
    else bufferevent_enable(bev, EV_READ);
}

static void received(struct bufferevent *bev, void *arg) {
    Connection *c = arg;
    struct evbuffer *in = bufferevent_get_input(bev), *out = bufferevent_get_output(bev);
    if (echo) {
        assert(!evbuffer_add_buffer(out, in));
    } else {
        // Pull up one head so parser callbacks see complete fields.
        size_t n = evbuffer_get_length(in);
        if (n > MAX_HEADERS) { drop(bev, 0, c); return; }
        struct evbuffer_ptr pos = evbuffer_search(in, "\r\n\r\n", 4, NULL);
        if (pos.pos < 0) return;
        size_t length = (size_t)pos.pos + 4;
        const char *head = (const char *)evbuffer_pullup(in, (ssize_t)length);
        assert(head);
        c->fields = c->host = c->host_value = 0;
        c->index = 2;
        if (llhttp_execute(&c->parser, head, length) != HPE_OK ||
            llhttp_get_http_major(&c->parser) != 1 || llhttp_get_http_minor(&c->parser) != 1 ||
            c->host != 1 || !c->host_value) {
            drop(bev, 0, c);
            return;
        }
        if (llhttp_get_method(&c->parser) != HTTP_GET) c->index = 2;
        int keep = llhttp_should_keep_alive(&c->parser);
        c->closing = !keep;
        const Reply *r = &replies[c->index][keep];
        evbuffer_drain(in, length);
        assert(!evbuffer_add_reference(out, r->data, r->len, NULL, NULL));
    }
    // Bound memory under backpressure to one response.
    bufferevent_disable(bev, EV_READ);
}

static void accept_conn(struct evconnlistener *ls, evutil_socket_t fd, struct sockaddr *addr,
                        int len, void *arg) {
    (void)addr; (void)len;
    int one = 1;
    assert(!setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one));
    Connection *c = calloc(1, sizeof(*c));
    assert(c);
    struct bufferevent *bev = bufferevent_socket_new(arg, fd, BEV_OPT_CLOSE_ON_FREE);
    assert(bev);
    if (!echo) {
        llhttp_init(&c->parser, HTTP_REQUEST, &settings);
        c->parser.data = c;
        struct timeval timeout = {10, 0};
        bufferevent_set_timeouts(bev, &timeout, &timeout);
    }
    bufferevent_setwatermark(bev, EV_READ, 0, echo ? 8192 : MAX_HEADERS + 1);
    bufferevent_setcb(bev, received, written, drop, c);
    bufferevent_enable(bev, EV_READ | EV_WRITE);
    if (++clients == MAX_CLIENTS) assert(!evconnlistener_disable(ls));
}

static void datagram(evutil_socket_t fd, short events, void *arg) {
    (void)events; (void)arg;
    unsigned char data[8192];
    for (int i = 0; i < 32; ++i) {
        struct sockaddr_in peer;
        socklen_t size = sizeof peer;
        ssize_t n = recvfrom(fd, data, sizeof data, 0, (struct sockaddr *)&peer, &size);
        if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) return;
        assert(n >= 0 && sendto(fd, data, n, 0, (struct sockaddr *)&peer, size) == n);
    }
}

int main(int argc, char **argv) {
    assert(argc == 3);
    signal(SIGPIPE, SIG_IGN);
    struct event_base *base = event_base_new();
    assert(base);
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    int fd;
    if (!strcmp(argv[1],"udp")) {
        fd = socket(AF_INET, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
        assert(fd >= 0 && !bind(fd, (struct sockaddr *)&addr, sizeof addr));
        struct event *event = event_new(base, fd, EV_READ | EV_PERSIST, datagram, NULL);
        assert(event && !event_add(event, NULL));
    } else {
        echo = !strcmp(argv[1],"tcp");
        if (!echo) {
            llhttp_settings_init(&settings);
            settings.on_url = url;
            settings.on_header_field = field;
            settings.on_header_value = value;
            FILE *asset = fopen(argv[2], "rb");
            assert(asset && !fseek(asset, 0, SEEK_END));
            long n = ftell(asset);
            assert(n > 0 && n <= 1048576);
            rewind(asset);
            unsigned char *data = malloc(n);
            assert(data && fread(data, 1, n, asset) == (size_t)n);
            fclose(asset);
            reply(0, "200 OK", "text/plain; charset=utf-8", "hello\n", 6);
            reply(1, "200 OK", "application/octet-stream", data, n);
            reply(2, "404 Not Found", "text/plain; charset=utf-8", "missing\n", 8);
            free(data);
        }
        listener = evconnlistener_new_bind(base, accept_conn, base, LEV_OPT_CLOSE_ON_FREE |
              LEV_OPT_REUSEABLE | LEV_OPT_CLOSE_ON_EXEC, 128, (struct sockaddr *)&addr, sizeof addr);
        assert(listener);
        fd = evconnlistener_get_fd(listener);
    }
    socklen_t length = sizeof addr;
    assert(!getsockname(fd, (struct sockaddr *)&addr, &length));
    printf("%u\n", ntohs(addr.sin_port));
    fflush(stdout);
    assert(!event_base_dispatch(base));
}
