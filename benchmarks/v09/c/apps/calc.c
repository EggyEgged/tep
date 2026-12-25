#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    char *s;
    const char *error;
} Parser;

static double expr(Parser *p, unsigned level);
static char peek(Parser *p) {
    p->s += strspn(p->s, " \t");
    return *p->s;
}
static double factor(Parser *p, unsigned level) {
    if (level > 64) {
        p->error = "nesting limit exceeded";
        return 0;
    }
    char c = peek(p);
    if (c == '-' || c == '+') {
        ++p->s;
        double x = factor(p, level + 1);
        return c == '-' ? -x : x;
    }
    if (c == '(') {
        ++p->s;
        double x = expr(p, level + 1);
        if (!p->error) {
            if (peek(p) != ')')
                p->error = "expected ')'";
            else
                ++p->s;
        }
        return x;
    }
    double value = 0, scale = 1;
    int point = 0;
    size_t digits = 0;
    while ((c = *p->s)) {
        if (c == '.' && !point)
            point = 1;
        else if (c >= '0' && c <= '9') {
            value = 10 * value + (c - '0');
            if (point)
                scale *= 10;
            ++digits;
        } else
            break;
        ++p->s;
    }
    if (!digits)
        p->error = "expected number or '('";
    if (digits > 300)
        p->error = "number too long";
    return value / scale;
}
static double term(Parser *p, unsigned level) {
    double x = factor(p, level);
    while (!p->error) {
        char op = peek(p);
        if (op != '*' && op != '/')
            break;
        p->s++;
        double y = factor(p, level);
        if (p->error)
            break;
        if (op == '*')
            x *= y;
        else if (y == 0)
            p->error = "division by zero";
        else
            x /= y;
    }
    return x;
}
static double expr(Parser *p, unsigned level) {
    double x = term(p, level);
    while (!p->error) {
        char op = peek(p);
        if (op != '+' && op != '-')
            break;
        p->s++;
        double y = term(p, level);
        x = op == '+' ? x + y : x - y;
    }
    return x;
}
int main(void) {
    char *line = NULL;
    size_t cap = 0;
    while (1) {
        if (fputs("> ", stdout) < 0 || fflush(stdout))
            return 1;
        if (getline(&line, &cap, stdin) < 0)
            break;
        line[strcspn(line, "\r\n")] = 0;
        Parser p = {.s = line};
        peek(&p);
        if (!strncmp(p.s, "quit", 4) && !p.s[4 + strspn(p.s + 4, " \t")])
            break;
        double x = expr(&p, 0);
        if (p.error)
            fprintf(stderr, "%s\n", p.error);
        else if (peek(&p))
            fprintf(stderr, "unexpected input at byte %td\n", p.s - line);
        else
            printf("%.17g\n", x);
    }
    free(line);
    return 0;
}
