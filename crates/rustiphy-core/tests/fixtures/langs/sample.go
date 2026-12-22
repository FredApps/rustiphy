package server

import (
	"fmt"

	"github.com/acme/app/store"
	log2 "github.com/acme/app/logging"
)

const MaxConns = 10

// Server serves.
// Second line.
type Server struct {
	Base
	addr string
}

type Handler interface {
	Handle(req string) error
}

type ID = string

func NewServer(addr string) *Server {
	fmt.Println(addr)
	return &Server{addr: addr}
}

func (s *Server) Run() error {
	s.listen()
	store.Open(s.addr)
	log2.Info("x")
	unknown.Do()
	_ = len(s.addr)
	return NewServer("a").Run()
}

func (s *Server) listen() {}
