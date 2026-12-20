package demo

import (
	"fmt"
)

// Supported Go subset fixture.
const limit = 10

type Server struct {
	Name string
	Port int
}

type Handler interface {
	Handle(req string) int
}

var (
	defaultPort int = 8080
	verbose bool
)

type Alias = Server

func add(a int, b int) int {
	return a + b
}

func (s *Server) Start(port int) error {
	if port < 0 {
		return nil
	}
	total := 0
	for i := 0; i < limit; i++ {
		total += i
	}
	items := []int{1, 2, 3}
	cfg := Server{Name: "srv", Port: port}
	for _, item := range items {
		total = total + item
	}
	switch total {
	case 0:
		fmt.Println("zero")
	case 1, 2:
		total++
	default:
		total--
	}
	if total > 0 {
		fmt.Println(cfg.Name, total)
	} else {
		fmt.Println("empty")
	}
	return nil
}
