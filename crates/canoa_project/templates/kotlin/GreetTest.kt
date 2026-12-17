package dev.example.hello

import dev.example.hello.greet.greet
import kotlin.test.Test
import kotlin.test.assertEquals

class GreetTest {
    @Test fun greetsByName() = assertEquals("Hello, Ann!", greet("Ann"))
}
