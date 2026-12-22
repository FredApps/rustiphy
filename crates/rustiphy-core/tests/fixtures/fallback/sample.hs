module Acme.Parser (parse, Token(..)) where

import qualified Data.Map as Map
import Acme.Lexer (tokenize)

{- block
data Hidden = Hidden
-}
data Token
  = Word String
  | Number Int
  deriving (Show)

type Tokens = [Token]

class Pretty a where
  pretty :: a -> String

-- | Parses.
parse :: String -> Tokens
parse input =
  map toToken (words input)

toToken :: String -> Token
toToken w
  | null w = Word w
  | otherwise = Word w
