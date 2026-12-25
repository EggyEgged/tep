// Encode Winsock handles in a separate domain from CRT file descriptors.
typedef SOCKET TepSocket;
#define NET_INVALID INVALID_SOCKET
#define NET_TAG (UINT64_C(1) << 63)
#define NET_BIND_OPT SO_EXCLUSIVEADDRUSE
#define NET_NO_SIGNAL 0
#define SHUT_RD SD_RECEIVE
#define SHUT_WR SD_SEND
#define SHUT_RDWR SD_BOTH
#define net_close closesocket
#define net_poll WSAPoll
static TepSocket net_socket_id(uint64_t value) { return value & ~NET_TAG; }
static uint64_t net_value(TepSocket fd) { return NET_TAG | fd; }

static INIT_ONCE winsock_once = INIT_ONCE_STATIC_INIT;
static BOOL CALLBACK start_winsock(PINIT_ONCE once, PVOID parameter, PVOID *context) {
    (void)once;
    (void)parameter;
    (void)context;
    WSADATA info;
    return WSAStartup(MAKEWORD(2, 2), &info) == 0;
}

static int net_errcode(int code) {
    switch (code) {
        case WSAEINTR: return EINTR;
        case WSAEINPROGRESS:
        case WSAEWOULDBLOCK: return EINPROGRESS;
        case WSAECONNRESET: return ECONNRESET;
        case WSAECONNREFUSED: return ECONNREFUSED;
        case WSAEADDRINUSE: return EADDRINUSE;
        case WSAEACCES: return EACCES;
        case WSAEMSGSIZE: return EMSGSIZE;
        case WSAETIMEDOUT: return ETIMEDOUT;
        case WSAENETUNREACH: return ENETUNREACH;
        default: return EIO;
    }
}
static int net_error(void) { return net_errcode(WSAGetLastError()); }
static int net_set_nonblock(SOCKET fd, int enabled) {
    u_long mode = enabled;
    return ioctlsocket(fd, FIONBIO, &mode) ? net_error() : 0;
}

static SOCKET win_set_flags(SOCKET fd, int nonblocking) {
    if (fd == INVALID_SOCKET) return fd;
    if (!(fd & NET_TAG) && !net_set_nonblock(fd, nonblocking) &&
        SetHandleInformation((HANDLE)fd, HANDLE_FLAG_INHERIT, 0)) return fd;
    int error = WSAGetLastError();
    closesocket(fd);
    WSASetLastError(error);
    return INVALID_SOCKET;
}

static SOCKET tep_socket(int family, int type, int protocol, int nonblocking) {
    return win_set_flags(WSASocketW(family, type, protocol, NULL, 0,
                         WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT), nonblocking);
}

static SOCKET tep_accept(SOCKET fd, int nonblocking) {
    return win_set_flags(accept(fd, NULL, NULL), nonblocking);
}

static int net_io_error(void) {
    int e = net_error();
    return e == EINPROGRESS ? ETIMEDOUT : e;
}

static int net_now_ms(uint64_t *out) {
    *out = GetTickCount64();
    return 0;
}
