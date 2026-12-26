// Independent low-overhead generator for the fixed loopback POST/GET fixture.
// Never accepts an address or sends outside IPv4 loopback.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <assert.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
#include <yyjson.h>

static uint64_t now(void) {
    struct timespec t;
    assert(clock_gettime(CLOCK_MONOTONIC, &t) == 0);
    return (uint64_t)t.tv_sec * 1000000000u + t.tv_nsec;
}

static int exchange(int port, const char *request, int code, const char *title,
                    char stamp[64], uint64_t *ns) {
    struct sockaddr_in addr = {
        .sin_family = AF_INET, .sin_port = htons(port),
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK)
    };
    size_t n = strlen(request), used = 0;
    char reply[8192];
    struct timeval limit = { .tv_sec = 5 };
    uint64_t start = now();
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    assert(fd >= 0);
    assert(setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof limit) == 0);
    assert(setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &limit, sizeof limit) == 0);
    assert(connect(fd, (struct sockaddr *)&addr, sizeof addr) == 0);
    for (size_t pos = 0; pos < n;) {
        ssize_t w = send(fd, request + pos, n - pos, MSG_NOSIGNAL);
        if (w < 0 && errno == EINTR) continue;
        assert(w > 0);
        pos += (size_t)w;
    }
    for (;;) {
        assert(used + 1 < sizeof reply);
        ssize_t got = recv(fd, reply + used, sizeof reply - 1 - used, 0);
        if (got < 0 && errno == EINTR) continue;
        assert(got >= 0);
        if (!got) break;
        used += (size_t)got;
    }
    *ns = now() - start;
    assert(close(fd) == 0);
    reply[used] = 0;
    char *body = strstr(reply, "\r\n\r\n");
    assert(body);
    body[2] = 0;
    body += 4;
    int status;
    assert(sscanf(reply, "HTTP/1.1 %d", &status) == 1 && status == code);
    assert(strcasestr(reply, "\r\nConnection: close\r\n"));
    assert(strcasestr(reply, "\r\nContent-Type: application/json"));
    const char *len = strcasestr(reply, "\r\nContent-Length:");
    size_t expected;
    assert(len && sscanf(len + strlen("\r\nContent-Length:"), "%zu", &expected) == 1);
    assert(expected == used - (size_t)(body - reply));
    yyjson_doc *doc = yyjson_read(body, expected, 0);
    assert(doc);
    yyjson_val *obj = yyjson_doc_get_root(doc);
    assert(yyjson_obj_size(obj) == 8);
    assert(yyjson_equals_str(yyjson_obj_get(obj,"title"), title));
    assert(yyjson_equals_str(yyjson_obj_get(obj,"status"), "open"));
    assert(yyjson_equals_str(yyjson_obj_get(obj,"priority"), "medium"));
    assert(yyjson_equals_str(yyjson_obj_get(obj,"description"), ""));
    assert(yyjson_is_null(yyjson_obj_get(obj,"due_date")));
    const char *ts = yyjson_get_str(yyjson_obj_get(obj,"created_at"));
    struct tm time = {0};
    assert(ts && strlen(ts) < 64 && strptime(ts, "%Y-%m-%dT%H:%M:%S", &time));
    assert(yyjson_equals_str(yyjson_obj_get(obj,"updated_at"),ts));
    if (code == 201) strcpy(stamp, ts);
    else assert(strcmp(stamp, ts) == 0);
    yyjson_val *key = yyjson_obj_get(obj,"id");
    assert(yyjson_is_uint(key) && yyjson_get_uint(key) && yyjson_get_uint(key) < INT_MAX);
    int id = (int)yyjson_get_uint(key);
    yyjson_doc_free(doc);
    return id;
}

void run_lane(int port, int lane, int pairs, int trial, uint64_t *latency, int *ids) {
    assert(port > 0 && port <= 65535);
    for (int i = 0; i < pairs; ++i) {
        char title[128], payload[200], request[640], stamp[64];
        int n = snprintf(title, sizeof title, "task %d / %d \"λ\" %d", trial, i, lane);
        assert(n > 0 && (size_t)n < sizeof title);
        n = snprintf(payload, sizeof payload,
                     "{\"title\": \"task %d / %d \\\"λ\\\" %d\"}", trial, i, lane);
        assert(n > 0 && (size_t)n < sizeof payload);
        n = snprintf(request, sizeof request,
                     "POST /tasks HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nAccept-Encoding: identity\r\n"
                     "Content-Length: %zu\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n%s",
                     port, strlen(payload), payload);
        assert(n > 0 && (size_t)n < sizeof request);
        ids[i] = exchange(port, request, 201, title, stamp, &latency[2*i]);
        n = snprintf(request, sizeof request,
                     "GET /tasks/%d HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nAccept-Encoding: identity\r\n"
                     "Connection: close\r\nContent-Type: application/json\r\n\r\n", ids[i], port);
        assert(n > 0 && (size_t)n < sizeof request);
        assert(exchange(port, request, 200, title, stamp, &latency[2*i+1]) == ids[i]);
    }
}
