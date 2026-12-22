defmodule Acme.Service do
  @moduledoc "Doc"
  alias Acme.Core.Repo
  alias Acme.Core.{Format, Util}
  import Ecto.Query
  use GenServer

  @limit 3

  # Doc.
  # More.
  def run(x) when x > 0 do
    helper(x)
    Repo.save(x)
    x |> helper()
    Enum.map(x, &helper/1)
  end

  def run(_), do: nil

  defp helper(x) do
    x
  end

  defmacro trace(x) do
    x
  end
end

defprotocol Acme.Runner do
  def go(x)
end

defimpl Acme.Runner, for: Integer do
  def go(x), do: x
end
