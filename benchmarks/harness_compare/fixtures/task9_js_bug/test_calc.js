const test = require("node:test");
const assert = require("node:assert");
const { add, multiply, divide } = require("./calc.js");

test("add", () => {
  assert.strictEqual(add(2, 3), 5);
  assert.strictEqual(add(-2, -3), -5);
});

test("multiply", () => {
  assert.strictEqual(multiply(4, 5), 20);
});

test("divide", () => {
  assert.strictEqual(divide(10, 2), 5);
});

test("divide by zero throws", () => {
  assert.throws(() => divide(1, 0), /division by zero/i);
});
