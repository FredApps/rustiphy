package com.acme.app

import com.acme.core.Repo
import com.acme.core.{Util, Format => Fmt}

/** Doc.
  * More.
  */
class Service(repo: Repo) extends Base with Runner {
  val Limit = 3
  def run(x: Int): Int = {
    helper(x)
    this.helper(x)
    repo.save(x)
    Registry.add(x)
    x
  }
  private def helper(x: Int): Unit = ()
}

trait Runner { def run(x: Int): Int }
object Registry { def add(x: Int): Unit = println(x) }
enum Mode { case A, B }
type Name = String
def topLevel(x: Int) = Registry.add(x)
