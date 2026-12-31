// A small web server for one page, for someone with a phone in the same Wi-Fi. Nothing in here waits, except for a phone that
// takes long to read its answer. On the Switch a call that waits would hold up the other threads' connections.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#ifndef MSG_NOSIGNAL
#define MSG_NOSIGNAL 0
#endif
// A login is about 1100 letters long, and what a browser sends with it not much more.
#define REQUEST_MAX 12288
// A browser opens several connections at once, and keeps some of them silent.
#define CONNECTIONS 6
#define SILENT_SECONDS 10

typedef struct {
    int socket;
    size_t length;
    time_t since;
    char text[REQUEST_MAX + 1];
} Connection;

typedef struct {
    int listener;
    Connection connections[CONNECTIONS];
} Door;

Door *asobi_door_open(const unsigned char address[4], unsigned short *port);
int asobi_door_look(Door *door, const char **text, size_t *length);
void asobi_door_answer(Door *door, int which, const char *text, size_t length);
void asobi_door_close(Door *door);

static void drop(Connection *c) {
    if (c->socket >= 0) close(c->socket);
    c->socket = -1;
}

// Port 0: any that is free. NULL when it can't be opened.
Door *asobi_door_open(const unsigned char address[4], unsigned short *port) {
    Door *door = calloc(1, sizeof *door);
    if (!door) return NULL;
    for (int i = 0; i < CONNECTIONS; i++) door->connections[i].socket = -1;
    door->listener = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(*port)};
    memcpy(&at.sin_addr, address, 4);
    socklen_t size = sizeof at;
    int yes = 1;
    if (door->listener >= 0) {
        setsockopt(door->listener, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof yes);
        if (!bind(door->listener, (struct sockaddr *)&at, sizeof at) && !listen(door->listener, CONNECTIONS) &&
            !getsockname(door->listener, (struct sockaddr *)&at, &size)) {
            *port = ntohs(at.sin_port);
            return door;
        }
    }
    asobi_door_close(door);
    return NULL;
}

// Whether all of the request is there.
static int complete(const char *text, size_t length) {
    const char *body = strstr(text, "\r\n\r\n");
    if (!body) return 0;
    unsigned long wanted = 0;
    for (const char *line = strstr(text, "\r\n"); line && line < body; line = strstr(line + 2, "\r\n"))
        if (!strncasecmp(line + 2, "Content-Length:", 15)) wanted = strtoul(line + 17, NULL, 10);
    return length - (size_t)(body + 4 - text) >= wanted;
}

static int readable(int socket) {
    struct pollfd wait = {.fd = socket, .events = POLLIN};
    int n = poll(&wait, 1, 0);
    return n < 0 && errno != EINTR ? -1 : n > 0 ? wait.revents : 0;
}

// The number of a connection whose request is there: it must get an answer. -1: none. -2: the door is broken, as after sleep.
int asobi_door_look(Door *door, const char **text, size_t *length) {
    int news = readable(door->listener);
    if (news < 0 || (news & (POLLERR | POLLHUP | POLLNVAL))) return -2;
    if (news & POLLIN) {
        int socket = accept(door->listener, NULL, NULL);
        if (socket >= 0) {
            // A free place, or that of the one who has been silent longest.
            Connection *c = &door->connections[0];
            for (int i = 0; i < CONNECTIONS && c->socket >= 0; i++)
                if (door->connections[i].socket < 0 || door->connections[i].since < c->since) c = &door->connections[i];
            drop(c);
            struct timeval limit = {.tv_sec = 5};
            setsockopt(socket, SOL_SOCKET, SO_SNDTIMEO, &limit, sizeof limit);
            c->socket = socket;
            c->length = 0;
            c->since = time(NULL);
        }
    }
    for (int i = 0; i < CONNECTIONS; i++) {
        Connection *c = &door->connections[i];
        if (c->socket < 0) continue;
        if (!readable(c->socket)) {
            if (time(NULL) - c->since > SILENT_SECONDS) drop(c);
            continue;
        }
        ssize_t n = recv(c->socket, c->text + c->length, REQUEST_MAX - c->length, 0);
        if (n <= 0) {
            drop(c);
            continue;
        }
        c->length += n;
        c->text[c->length] = 0;
        if (complete(c->text, c->length)) {
            *text = c->text;
            *length = c->length;
            return i;
        }
        if (c->length == REQUEST_MAX) drop(c);
    }
    return -1;
}

void asobi_door_answer(Door *door, int which, const char *text, size_t length) {
    Connection *c = &door->connections[which];
    while (length) {
        ssize_t n = send(c->socket, text, length, MSG_NOSIGNAL);
        if (n <= 0) break;
        text += n;
        length -= n;
    }
    drop(c);
}

void asobi_door_close(Door *door) {
    for (int i = 0; i < CONNECTIONS; i++) drop(&door->connections[i]);
    if (door->listener >= 0) close(door->listener);
    free(door);
}
