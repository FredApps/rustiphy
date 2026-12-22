CC := gcc

.PHONY: all
all: build test

build: main.c
	$(CC) -o app main.c

test:
	./app --test
