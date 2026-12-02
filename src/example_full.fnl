<< Объявления типов >>
type [List x]: Cons x [List x] | Nil.
type [Pair x y]: Pair x y.
type [Letter]: A | B | C | D.

<< Объединение двух списков >>
fun (zip [List x] [List y]) -> [List [Pair x y]]:
(zip [Cons x xs] [Cons y ys]) -> [Cons [Pair x y] (zip xs ys)] |
(zip xs ys) -> [Nil].

<< Декартово произведение >>
fun (cart_prod [List x] [List y]) -> [List [Pair x y]]:
(cart_prod [Cons x xs] ys) -> (append (bind x ys) (cart_prod xs ys)) |
(cart_prod [Nil] ys) -> [Nil]. 

fun (bind x [List y]) -> [List [Pair x y]]:
(bind x [Cons y ys]) -> [Cons [Pair x y] (bind x ys)] |
(bind x [Nil]) -> [Nil].

<< Конкатенация списков >>
fun (append [List x] [List x]) -> [List x]:
(append [Cons x xs] ys) -> [Cons x (append xs ys)] |
(append [Nil] ys) -> ys.

<< Расплющивание вложенного списка >>
fun (flat [List [List x]]) -> [List x]:
(flat [Cons [Cons x xs] xss]) -> [Cons x (flat [Cons xs xss])] |
(flat [Cons [Nil] xss]) -> (flat xss) |
(flat [Nil]) -> [Nil].

<< Сумма элементов списка >>
fun (sum [List Int]) -> Int:
(sum [Cons x xs]) -> (add x (sum xs)) |
(sum [Nil]) -> 0.

<< Вычисление полинома по схеме Горнера >>
fun (polynom Int [List Int]) -> Int:
(polynom x [Nil]) -> 0 |
(polynom x [Cons coef coefs]) -> (add (mul (polynom x coefs) x) coef).

<< Вычисление полинома x³+x²+x+1 >> fun (polynom1111 Int) -> Int:
(polynom1111 x) -> (polynom x [Cons 1 [Cons 1 [Cons 1 [Cons 1 [Nil]]]]]).

<< Функция, заменяющая A на B >>
fun (fab [List Letter]) -> [List Letter]:
(fab [Cons [A] xs]) -> [Cons [B] (fab xs)] |
(fab [Cons x xs]) -> [Cons x (fab xs)] |
(fab [Nil]) -> [Nil].

<< Функция, заменяющая B на C >>
fun (fbc [List Letter]) -> [List Letter]:
(fbc [Cons [B] xs]) -> [Cons [C] (fbc xs)] |
(fbc [Cons x xs]) -> [Cons x (fbc xs)] |
(fbc [Nil]) -> [Nil].

<< Функция, заменяющая A и B на C >>
fun (fabc [List Letter]) -> [List Letter]:
(fabc xs) -> (fbc (fab xs)).
