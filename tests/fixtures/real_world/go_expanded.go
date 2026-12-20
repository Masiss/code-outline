package demo

import "fmt"


func split(a int) (int, error) {
	return a, nil
}

func withNamed(x int) (total int, err error) {
	total = x
	return
}

func variadic(prefix string, values ...int) {
	fmt.Println(prefix, len(values))
}

func inspect(value any) {
	text, ok := value.(string)
	fmt.Println(text, ok)
	switch value.(type) {
	case string:
		fmt.Println("string")
	default:
		fmt.Println("other")
	}
}
