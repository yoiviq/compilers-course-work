type [List x]: Cons x [List x] | Nil.
type [Pair x y]: Pair x y.
type [Letter]: A | B | C | D.


fun (zip [List x] [List y]) -> [List [Pair x y]]:
(zip [Cons x xs] [Cons y ys]) -> [Cons [Pair x y] (zip xs ys)] |
(zip xs ys) -> [Nil].