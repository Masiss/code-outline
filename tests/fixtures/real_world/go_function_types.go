package sample

// Function signatures modeled on standard-library types such as bufio.SplitFunc
// and io/fs.WalkDirFunc, plus bounded unnamed and variadic signature cases.
type SplitFunc func(data []byte, atEOF bool) (advance int, token []byte, err error)
type WalkDirFunc func(path string, d DirEntry, err error) error
type FilterFunc func(int, string, ...byte) (bool, error)
type NestedFunc func(func(int) error) func(...string) error

type HandlerSet struct {
    Handle func([]byte) error
}
