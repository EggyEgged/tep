// Darwin supplies descriptor flags separately from socket()/accept()/pipe().
// Keep the fd private until all flags have been installed. The spawn path also
// uses POSIX_SPAWN_CLOEXEC_DEFAULT so concurrent opens cannot leak into it.
#include <fcntl.h>
#include <sys/socket.h>
#include <pthread.h>
#include <signal.h>
#include <time.h>

static int darwin_fd(int fd, int nonblocking) {
    if (fd < 0) return fd;
    int flags = fcntl(fd, F_GETFL);
    if (flags >= 0 && fcntl(fd, F_SETFD, FD_CLOEXEC) >= 0 &&
        fcntl(fd, F_SETFL, nonblocking ? flags | O_NONBLOCK : flags & ~O_NONBLOCK) >= 0)
        return fd;
    int error = errno;
    close(fd);
    errno = error;
    return -1;
}

static int darwin_socket(int fd, int nonblocking) {
    fd = darwin_fd(fd, nonblocking);
    if (fd < 0) return fd;
    int on = 1;
    if (!setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on)) return fd;
    int error = errno;
    close(fd);
    errno = error;
    return -1;
}

static int darwin_pipe(int fd[2]) {
    if (pipe(fd)) return -1;
    if (darwin_fd(fd[0], 1) < 0) {
        int error = errno;
        close(fd[1]);
        errno = error;
        return -1;
    }
    if (darwin_fd(fd[1], 1) < 0) {
        int error = errno;
        close(fd[0]);
        errno = error;
        return -1;
    }
    return 0;
}

#include "relative_wait.inc"
