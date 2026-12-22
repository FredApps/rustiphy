package com.acme.app

import com.acme.core.Repo
import com.acme.core.format as fmt

const val LIMIT = 3

/**
 * Doc.
 * More.
 */
class Service(private val repo: Repo) : Base(repo), Runner {
    override fun run(x: Int): Int {
        helper(x)
        this.helper(x)
        repo.save(x)
        Repo.open(x)
        fmt(x)
        return x
    }

    private fun helper(x: Int) {}

    companion object {
        fun create(): Service = Service(Repo())
    }
}

interface Runner {
    fun run(x: Int): Int
}

object Registry {
    fun add(x: Int) {}
}

enum class Mode {
    A,
    B,
}

typealias Name = String

fun topLevel(x: Int) = Registry.add(x)
fun String.shout(): String = this
