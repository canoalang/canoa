import { greet, type User } from "./greet.cn";
import { double, label } from "./math.canoa";

const user: User = { name: label("Ada") };
console.log(greet(user));
console.log(double(21));
