package dev.example.kotlin

import dev.example.kotlin.contract.contract
import kotlinx.coroutines.runBlocking

// The server of the contract test: `./gradlew run --args=http://127.0.0.1:8080`.
fun main(args: Array<String>) {
    val text = runBlocking { contract(args.firstOrNull() ?: "http://127.0.0.1:8080") }
    System.out.write(text.toByteArray())
    System.out.flush()
}
