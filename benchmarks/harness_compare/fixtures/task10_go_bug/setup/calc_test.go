package calcgo

import "testing"

func TestAdd(t *testing.T) {
	if got := Add(2, 3); got != 5 {
		t.Fatalf("Add(2,3) = %d, want 5", got)
	}
}

func TestMultiply(t *testing.T) {
	if got := Multiply(4, 5); got != 20 {
		t.Fatalf("Multiply(4,5) = %d, want 20", got)
	}
}

func TestDivide(t *testing.T) {
	if got := Divide(10, 2); got != 5 {
		t.Fatalf("Divide(10,2) = %d, want 5", got)
	}
}

func TestDivideByZeroPanics(t *testing.T) {
	defer func() {
		if recover() == nil {
			t.Fatal("Divide(1,0) did not panic")
		}
	}()
	_ = Divide(1, 0)
}
