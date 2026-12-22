<?php

namespace Acme\App;

use Acme\Core\Repo;
use Acme\Core\Format as Fmt;

require_once 'lib/boot.php';

const LIMIT = 3;

/**
 * Doc.
 * More.
 */
class Service extends Base implements Runner
{
    use Loggable;
    const MODE = 1;

    public function __construct(private Repo $repo) {}

    public function run(int $x): int
    {
        $this->helper($x);
        self::make();
        $this->repo->save($x);
        Repo::open($x);
        top_level($x);
        strlen("a");
        $r = new Repo($x);
        return $x;
    }

    private function helper(int $x): void {}
    public static function make(): void {}
}

interface Runner { public function run(int $x): int; }
trait Loggable { public function log() {} }
enum Suit { case Hearts; }

function top_level(int $x): int { return $x; }
