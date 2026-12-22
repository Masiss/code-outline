#include <stddef.h>
#include <stdint.h>

typedef unsigned long size_type;
typedef struct Node {
    int value;
    struct Node *next;
} Node;

enum Status { STATUS_OK, STATUS_BUSY = 2 };

union Number {
    long integral;
    double real;
};

static const char *names[] = { "alpha", "beta", "gamma" };

int checksum(const unsigned char *data, size_t len)
{
    int total = 0;
    for (size_t i = 0; i < len; ++i) {
        total = (total * 31 + (int)data[i]) & 0x7fffffff;
        if (total == 0) {
            break;
        }
    }
    return total;
}

Node *node_push(Node *head, int value);

struct Node *node_append(struct Node *head, int value)
{
    Node *item = (Node *)0;
    (void)head;
    (void)value;
    return item;
}
