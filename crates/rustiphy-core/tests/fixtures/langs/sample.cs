using System;
using Acme.Core;

namespace Acme.App
{
    /// <summary>Doc.</summary>
    /// <remarks>More.</remarks>
    public class Service : BaseService, IRunner
    {
        public const int Limit = 3;
        private readonly Repo _repo;
        public string Name { get; set; }

        public Service(Repo repo) { _repo = repo; }

        public int Run(int x)
        {
            Helper(x);
            this.Helper(x);
            _repo.Save(x);
            Util.Format(x);
            var w = new Worker();
            return x;
        }

        private void Helper(int x) => Console.WriteLine(x);
    }

    public interface IRunner { int Run(int x); }
    public struct Point { public int X; }
    public enum Mode { A, B }
    public record Person(string Name);
}
