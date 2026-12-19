/* Minimal reproducible hardware-counter wrapper for E1 profiling.
 * Usage: perf_exec <command> [args...]
 * Opens per-process perf events at exec time and prints scaled counters.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <linux/perf_event.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

struct event {
    const char *name;
    uint32_t type;
    uint64_t config;
    int fd;
    uint64_t value;
    uint64_t enabled;
    uint64_t running;
};

static long perf_open(struct perf_event_attr *attr, pid_t pid) {
    return syscall(SYS_perf_event_open, attr, pid, -1, -1, 0);
}

static int open_event(struct event *event, pid_t pid) {
    struct perf_event_attr attr;
    memset(&attr, 0, sizeof(attr));
    attr.type = event->type;
    attr.size = sizeof(attr);
    attr.config = event->config;
    attr.disabled = 1;
    attr.exclude_kernel = 1;
    attr.exclude_hv = 1;
    attr.inherit = 0;
    attr.read_format = PERF_FORMAT_TOTAL_TIME_ENABLED | PERF_FORMAT_TOTAL_TIME_RUNNING;
    event->fd = (int)perf_open(&attr, pid);
    if (event->fd < 0) {
        fprintf(stderr, "perf_exec: open %s failed: %s\n", event->name, strerror(errno));
        return -1;
    }
    return 0;
}

static void read_event(struct event *event) {
    uint64_t data[3] = {0, 0, 0};
    ssize_t got = read(event->fd, data, sizeof(data));
    if (got == (ssize_t)sizeof(data)) {
        event->value = data[0];
        event->enabled = data[1];
        event->running = data[2];
    } else {
        event->value = 0;
        event->enabled = 0;
        event->running = 0;
    }
}

int main(int argc, char **argv) {
    int two_stage = 0;
    int argi = 1;
    if (argi < argc && strcmp(argv[argi], "--two-stage") == 0) {
        two_stage = 1;
        argi++;
    }
    if (argi >= argc) {
        fprintf(stderr, "usage: perf_exec [--two-stage] <command> [args...]\n");
        return 2;
    }
    pid_t child = fork();
    if (child < 0) {
        fprintf(stderr, "perf_exec: fork failed: %s\n", strerror(errno));
        return 2;
    }
    if (child == 0) {
        raise(SIGSTOP);
        execvp(argv[argi], &argv[argi]);
        fprintf(stderr, "perf_exec: exec %s failed: %s\n", argv[argi], strerror(errno));
        _exit(127);
    }
    int status = 0;
    if (waitpid(child, &status, WUNTRACED) != child) {
        fprintf(stderr, "perf_exec: waitpid stop failed: %s\n", strerror(errno));
        return 2;
    }
    struct event events[] = {
        {"cycles", PERF_TYPE_HARDWARE, PERF_COUNT_HW_CPU_CYCLES, -1, 0, 0, 0},
        {"instructions", PERF_TYPE_HARDWARE, PERF_COUNT_HW_INSTRUCTIONS, -1, 0, 0, 0},
        {"branch_instructions", PERF_TYPE_HARDWARE, PERF_COUNT_HW_BRANCH_INSTRUCTIONS, -1, 0, 0, 0},
        {"branch_misses", PERF_TYPE_HARDWARE, PERF_COUNT_HW_BRANCH_MISSES, -1, 0, 0, 0},
        {"cache_references", PERF_TYPE_HARDWARE, PERF_COUNT_HW_CACHE_REFERENCES, -1, 0, 0, 0},
        {"cache_misses", PERF_TYPE_HARDWARE, PERF_COUNT_HW_CACHE_MISSES, -1, 0, 0, 0},
    };
    size_t count = sizeof(events) / sizeof(events[0]);
    for (size_t i = 0; i < count; i++) {
        if (open_event(&events[i], child) != 0) {
            kill(child, SIGKILL);
            waitpid(child, NULL, 0);
            return 2;
        }
    }
    if (two_stage) {
        kill(child, SIGCONT);
        if (waitpid(child, &status, WUNTRACED) != child || !WIFSTOPPED(status)) {
            fprintf(stderr, "perf_exec: child did not enter second stop\n");
            return 2;
        }
    }
    for (size_t i = 0; i < count; i++) {
        ioctl(events[i].fd, PERF_EVENT_IOC_RESET, 0);
        ioctl(events[i].fd, PERF_EVENT_IOC_ENABLE, 0);
    }
    kill(child, SIGCONT);
    if (waitpid(child, &status, 0) != child) {
        fprintf(stderr, "perf_exec: waitpid child failed: %s\n", strerror(errno));
        return 2;
    }
    for (size_t i = 0; i < count; i++) {
        ioctl(events[i].fd, PERF_EVENT_IOC_DISABLE, 0);
        read_event(&events[i]);
        uint64_t scaled = events[i].value;
        if (events[i].running > 0 && events[i].running < events[i].enabled) {
            scaled = (uint64_t)((long double)events[i].value * events[i].enabled / events[i].running);
        }
        printf("perf.%s.raw=%llu\n", events[i].name, (unsigned long long)events[i].value);
        printf("perf.%s.scaled=%llu\n", events[i].name, (unsigned long long)scaled);
        printf("perf.%s.enabled=%llu\n", events[i].name, (unsigned long long)events[i].enabled);
        printf("perf.%s.running=%llu\n", events[i].name, (unsigned long long)events[i].running);
        close(events[i].fd);
    }
    if (WIFEXITED(status)) {
        printf("perf.child_exit=%d\n", WEXITSTATUS(status));
        return WEXITSTATUS(status);
    }
    if (WIFSIGNALED(status)) {
        printf("perf.child_signal=%d\n", WTERMSIG(status));
        return 128 + WTERMSIG(status);
    }
    return 1;
}
