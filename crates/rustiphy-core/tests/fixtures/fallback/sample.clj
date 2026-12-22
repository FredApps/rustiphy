(ns acme.core
  (:require [clojure.string :as str]))

(def limit 3)

(defn helper [x]
  (inc x))

(defn run
  "Doc (paren"
  [x]
  (helper x))
