package dev.example.kotlin.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import dev.example.kotlin.android.kotlin.contract.contract

// One screen: the report of the contract test against the server of the host machine
// (`10.0.2.2` is the host of an emulator). `ci/test_gradle.py --device <serial>` runs it.
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            val report by produceState("...") { value = contract("http://10.0.2.2:8080") }
            Text(report, modifier = androidx.compose.ui.Modifier.verticalScroll(rememberScrollState()))
        }
    }
}
