// pthread_cond_timedwait_relative_np uses a relative interval. Convert each
// monotonic deadline immediately before sleeping, including spurious wakes.
static int tep_cond_wait_until(pthread_cond_t *cv, pthread_mutex_t *mu,
                               const struct timespec *deadline) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now)) return errno;
    struct timespec rem = {deadline->tv_sec - now.tv_sec, deadline->tv_nsec - now.tv_nsec};
    if (rem.tv_nsec < 0) { rem.tv_nsec += 1000000000L; --rem.tv_sec; }
    if (rem.tv_sec < 0) return ETIMEDOUT;
    return pthread_cond_timedwait_relative_np(cv, mu, &rem);
}
