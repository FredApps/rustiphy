package com.acme.app;

import com.acme.core.Repo;
import static com.acme.core.Util.format;
import java.util.List;

/**
 * Service doc.
 * More.
 */
public class Sample extends Base implements Runner, Closeable {
    public static final int LIMIT = 3;
    private final Repo repo;

    public Sample(Repo repo) { this.repo = repo; }

    @Override
    public int run(int x) {
        helper(x);
        this.helper(x);
        repo.save(x);
        Repo.open(x);
        new Repo(x);
        return x;
    }

    private void helper(int x) {}

    enum Mode { A, B }
    record Pair(int a, int b) {}
}

interface Runner { int run(int x); }
